use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::audio_analysis::{AudioAnalysisData, AudioAnalyzer, SharedAudioAnalysis};
use crate::audio_dsp::{EqualizerProcessor, EqualizerSettings};
use lofty::file::AudioFile;
use rodio::Source;
use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rodio::cpal::{self, Sample as CpalSample, SampleFormat, SupportedStreamConfig};
use rodio::dynamic_mixer::{self, DynamicMixerController};
use rodio::source::SeekError;
use serde::Serialize;
use symphonia::core::audio::{AudioBufferRef, SampleBuffer, SignalSpec};
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, SeekedTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

const MAX_DECODE_RETRIES: usize = 5;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(6);
const SEEK_CALLBACK_TIMEOUT: Duration = Duration::from_millis(450);
const POLL_INTERVAL: Duration = Duration::from_millis(60);
const MAX_NORMALIZATION_CACHE_ENTRIES: usize = 512;

#[derive(Debug, Clone, Serialize)]
pub struct AudioPlaybackState {
    pub is_playing: bool,
    pub position: f64,
    pub duration: f64,
    pub ended: bool,
    pub path: Option<String>,
    pub error: Option<String>,
    pub visualization: AudioAnalysisData,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_available: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioOutputState {
    pub devices: Vec<AudioOutputDevice>,
    pub selected_device_id: Option<String>,
    pub selected_device_name: Option<String>,
    pub active_device_name: Option<String>,
}

struct SharedStatus {
    is_playing: bool,
    duration: f64,
    ended: bool,
    path: Option<String>,
    error: Option<String>,
    generation: u64,
}

enum AudioCommand {
    Play {
        path: String,
        volume: f32,
        duration_hint: Option<f64>,
        origin: Option<Instant>,
        reply: SyncSender<Result<f64, String>>,
    },
    Pause(SyncSender<Result<(), String>>),
    Resume(SyncSender<Result<(), String>>),
    Stop(SyncSender<Result<(), String>>),
    Seek {
        position_secs: f64,
        reply: SyncSender<Result<f64, String>>,
    },
    SetVolume(f32),
    SetNormalizationEnabled(bool),
    ListOutputDevices(SyncSender<Result<AudioOutputState, String>>),
    SetOutputDevice {
        device_id: Option<String>,
        reply: SyncSender<Result<AudioOutputState, String>>,
    },
    SetSelectedDevice(Option<String>),
    GetPosition(SyncSender<f64>),
}

pub struct AudioEngineState {
    tx: Sender<AudioCommand>,
    shared: Arc<Mutex<SharedStatus>>,
    equalizer_settings: Arc<EqualizerSettings>,
    visualization: Arc<SharedAudioAnalysis>,
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_windows_drive_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

/// Normalizes a local filesystem path or Tauri asset/file URL across Linux,
/// Windows, and macOS without corrupting Windows drive letters or UNC paths.
pub(crate) fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let (from_url, remainder, is_file_scheme) =
        if let Some(rest) = trimmed.strip_prefix("asset://localhost/") {
            (true, rest, false)
        } else if let Some(rest) = trimmed.strip_prefix("http://asset.localhost/") {
            (true, rest, false)
        } else if let Some(rest) = trimmed.strip_prefix("https://asset.localhost/") {
            (true, rest, false)
        } else if let Some(rest) = trimmed.strip_prefix("file://localhost/") {
            (true, rest, true)
        } else if let Some(rest) = trimmed.strip_prefix("file://") {
            (true, rest, true)
        } else {
            return trimmed.to_string();
        };

    let _ = from_url;
    // Strip optional query/fragment added by caches on URL forms.
    let without_query = remainder
        .split_once('?')
        .map(|(head, _)| head)
        .unwrap_or(remainder);
    let mut decoded = percent_decode(without_query);

    // Handle `file://server/share/file.mp3` (Windows UNC share URL).
    if is_file_scheme
        && !decoded.starts_with('/')
        && !decoded.starts_with('\\')
        && !is_windows_drive_path(&decoded)
    {
        return format!("\\\\{}", decoded.replace('/', "\\"));
    }

    // Collapse multiple leading slashes (e.g. `///home/...` or `///C:/...`)
    // unless it is a Windows verbatim/UNC path (`\\?\...` or `//?/C:/...`).
    if decoded.starts_with("//?/") || decoded.starts_with("\\\\?\\") {
        if decoded.starts_with("//?/") {
            decoded = format!("\\\\?\\{}", &decoded[4..]);
        }
        return decoded;
    }

    // Strip leading slashes before a Windows drive letter (`"/C:/..."` or `"/C:\..."`).
    let stripped_slashes = decoded.trim_start_matches('/');
    if is_windows_drive_path(stripped_slashes) {
        return stripped_slashes.to_string();
    }

    // Windows UNC or verbatim path encoded inside asset URL (`/\\?\C:\...` or `/\\server\...`).
    if stripped_slashes.starts_with("\\\\") {
        return stripped_slashes.to_string();
    }

    if decoded.starts_with('/') {
        // Collapse accidental `//home/...` into `/home/...`.
        format!("/{}", decoded.trim_start_matches('/'))
    } else {
        format!("/{decoded}")
    }
}

fn read_lofty_duration(path: &Path) -> Option<f64> {
    let tagged = lofty::probe::read_from_path(path).ok()?;
    let secs = tagged.properties().duration().as_secs_f64();
    if secs.is_finite() && secs > 0.0 {
        Some(secs)
    } else {
        None
    }
}

fn time_to_secs(time: Time) -> f64 {
    (time.seconds as f64 + time.frac).max(0.0)
}

fn format_symphonia_error(err: &SymphoniaError) -> String {
    match err {
        SymphoniaError::IoError(e) => format!("I/O error: {e}"),
        SymphoniaError::DecodeError(msg) => format!("decode error: {msg}"),
        SymphoniaError::SeekError(kind) => format!("seek error: {kind:?}"),
        SymphoniaError::Unsupported(msg) => format!("unsupported format or codec: {msg}"),
        SymphoniaError::LimitError(msg) => format!("stream limit exceeded: {msg}"),
        SymphoniaError::ResetRequired => "decoder reset required".to_string(),
    }
}

struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    spec: SignalSpec,
    buffer: SampleBuffer<f32>,
    buffer_offset: usize,
    total_duration: Option<Duration>,
    position_frames: u64,
}

impl SymphoniaSource {
    fn open(path: &Path) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase());

        if let Some(ref ext_str) = ext {
            match Self::open_with_hint(path, Some(ext_str.as_str())) {
                Ok(src) => return Ok(src),
                Err(first_err) => {
                    // Retry without extension hint in case the file extension does not match its container.
                    if let Ok(src) = Self::open_with_hint(path, None) {
                        return Ok(src);
                    }
                    return Err(first_err);
                }
            }
        }

        Self::open_with_hint(path, None)
    }

    fn open_with_hint(path: &Path, extension: Option<&str>) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("Could not open audio file '{}': {e}", path.display()))?;

        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }

        let format_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .map_err(|e| {
                format!(
                    "Could not probe audio container '{}': {}",
                    path.display(),
                    format_symphonia_error(&e)
                )
            })?;

        let mut format = probed.format;

        // Prefer the default track if supported, otherwise pick the first supported audio track.
        let mut candidate_ids: Vec<u32> = Vec::new();
        if let Some(default_track) = format.default_track() {
            if default_track.codec_params.codec != CODEC_TYPE_NULL {
                candidate_ids.push(default_track.id);
            }
        }
        for track in format.tracks() {
            if track.codec_params.codec != CODEC_TYPE_NULL && !candidate_ids.contains(&track.id) {
                candidate_ids.push(track.id);
            }
        }

        if candidate_ids.is_empty() {
            return Err(format!(
                "No supported audio stream found in '{}'",
                path.display()
            ));
        }

        let mut selected: Option<(u32, Box<dyn Decoder>, Option<Duration>)> = None;
        let mut last_codec_err: Option<String> = None;

        for id in candidate_ids {
            let Some(track) = format.tracks().iter().find(|t| t.id == id) else {
                continue;
            };
            match symphonia::default::get_codecs()
                .make(&track.codec_params, &DecoderOptions::default())
            {
                Ok(dec) => {
                    let symphonia_dur = track
                        .codec_params
                        .time_base
                        .zip(track.codec_params.n_frames)
                        .map(|(base, frames)| {
                            let secs = time_to_secs(base.calc_time(frames));
                            Duration::from_secs_f64(secs)
                        })
                        .filter(|d| !d.is_zero());
                    selected = Some((id, dec, symphonia_dur));
                    break;
                }
                Err(e) => {
                    last_codec_err = Some(format_symphonia_error(&e));
                }
            }
        }

        let (track_id, mut decoder, symphonia_dur) = selected.ok_or_else(|| {
            format!(
                "Unsupported audio codec in '{}': {}",
                path.display(),
                last_codec_err.unwrap_or_else(|| "no matching decoder".to_string())
            )
        })?;

        let (spec, buffer) = Self::decode_next_valid_packet(&mut *format, &mut *decoder, track_id)
            .ok_or_else(|| {
                format!(
                    "Audio file '{}' contained no decodable audio frames",
                    path.display()
                )
            })?;

        if spec.channels.count() == 0 || spec.rate == 0 {
            return Err(format!(
                "Audio file '{}' reported invalid audio parameters (channels={}, rate={})",
                path.display(),
                spec.channels.count(),
                spec.rate
            ));
        }

        let total_duration = read_lofty_duration(path)
            .map(Duration::from_secs_f64)
            .or(symphonia_dur);

        Ok(Self {
            format,
            decoder,
            track_id,
            spec,
            buffer,
            buffer_offset: 0,
            total_duration,
            position_frames: 0,
        })
    }

    fn decode_next_valid_packet(
        format: &mut dyn FormatReader,
        decoder: &mut dyn Decoder,
        track_id: u32,
    ) -> Option<(SignalSpec, SampleBuffer<f32>)> {
        let mut decode_errors = 0usize;
        loop {
            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(_) => return None,
            };
            if packet.track_id() != track_id {
                continue;
            }
            match decoder.decode(&packet) {
                Ok(decoded) => {
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }
                    let spec = *decoded.spec();
                    let buf = Self::to_sample_buffer(decoded, &spec);
                    if buf.samples().is_empty() {
                        continue;
                    }
                    return Some((spec, buf));
                }
                Err(SymphoniaError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    decode_errors += 1;
                    if decode_errors > MAX_DECODE_RETRIES {
                        return None;
                    }
                    continue;
                }
                Err(_) => return None,
            }
        }
    }

    fn to_sample_buffer(decoded: AudioBufferRef<'_>, spec: &SignalSpec) -> SampleBuffer<f32> {
        let capacity = symphonia::core::units::Duration::from(decoded.capacity() as u64);
        let mut buffer = SampleBuffer::<f32>::new(capacity, *spec);
        buffer.copy_interleaved_ref(decoded);
        buffer
    }

    fn current_position_secs(&self) -> f64 {
        if self.spec.rate == 0 {
            return 0.0;
        }
        self.position_frames as f64 / self.spec.rate as f64
    }

    fn seek_to_secs(&mut self, target_secs: f64) -> Result<f64, String> {
        let mut clamped = target_secs.max(0.0);
        if let Some(total) = self.total_duration {
            let total_secs = total.as_secs_f64();
            if total_secs > 0.01 {
                clamped = clamped.min((total_secs - 0.005).max(0.0));
            }
        }

        let time = Time::from(clamped);
        let seek_res = match self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(self.track_id),
            },
        ) {
            Ok(res) => res,
            Err(SymphoniaError::Unsupported(_)) => self
                .format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
                .map_err(|e| format!("Seeking failed: {}", format_symphonia_error(&e)))?,
            Err(e) => return Err(format!("Seeking failed: {}", format_symphonia_error(&e))),
        };

        self.decoder.reset();

        let channels = self.spec.channels.count().max(1);
        let channel_phase = self.buffer_offset % channels;

        self.refine_after_seek(seek_res, clamped, channel_phase)
    }

    fn refine_after_seek(
        &mut self,
        seek_res: SeekedTo,
        requested_secs: f64,
        channel_phase: usize,
    ) -> Result<f64, String> {
        let mut samples_to_pass = seek_res.required_ts.saturating_sub(seek_res.actual_ts);

        let mut decode_errors = 0usize;
        let mut current_packet;

        // Skip packets strictly before the target timestamp.
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(e) => {
                    return Err(format!(
                        "Seek failed at EOF: {}",
                        format_symphonia_error(&e)
                    ));
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            if packet.dur() > samples_to_pass {
                current_packet = Some(packet);
                break;
            }
            samples_to_pass = samples_to_pass.saturating_sub(packet.dur());
        }

        let decoded_buf = loop {
            let packet = match current_packet.take() {
                Some(p) => p,
                None => self
                    .format
                    .next_packet()
                    .map_err(|e| format!("Seek decode failed: {}", format_symphonia_error(&e)))?,
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    if decoded.frames() == 0 {
                        continue;
                    }
                    let spec = *decoded.spec();
                    let buf = Self::to_sample_buffer(decoded, &spec);
                    break (spec, buf);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    decode_errors += 1;
                    if decode_errors > MAX_DECODE_RETRIES {
                        return Err("Seek failed after consecutive decode errors".to_string());
                    }
                    continue;
                }
                Err(e) => {
                    return Err(format!(
                        "Seek decode failed: {}",
                        format_symphonia_error(&e)
                    ));
                }
            }
        };

        self.spec = decoded_buf.0;
        self.buffer = decoded_buf.1;

        let channels = self.spec.channels.count().max(1);
        let max_offset = self.buffer.samples().len().saturating_sub(channels);
        let skip_samples = (samples_to_pass as usize).saturating_mul(channels);
        self.buffer_offset = (skip_samples + channel_phase).min(max_offset);

        let landed_secs = if let Some(tb) = self
            .format
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)
            .and_then(|t| t.codec_params.time_base)
        {
            let target_ts = seek_res.actual_ts.saturating_add(samples_to_pass);
            time_to_secs(tb.calc_time(target_ts))
        } else {
            requested_secs
        };

        self.position_frames = (landed_secs * self.spec.rate as f64).round().max(0.0) as u64;
        Ok(self.current_position_secs())
    }
}

impl Iterator for SymphoniaSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        if self.buffer_offset >= self.buffer.samples().len() {
            let (spec, buf) = Self::decode_next_valid_packet(
                &mut *self.format,
                &mut *self.decoder,
                self.track_id,
            )?;
            self.spec = spec;
            self.buffer = buf;
            self.buffer_offset = 0;
        }

        let sample = *self.buffer.samples().get(self.buffer_offset)?;
        self.buffer_offset += 1;
        let channels = self.spec.channels.count().max(1);
        if self.buffer_offset % channels == 0 {
            self.position_frames = self.position_frames.saturating_add(1);
        }
        Some(sample)
    }
}

impl Source for SymphoniaSource {
    #[inline]
    fn current_frame_len(&self) -> Option<usize> {
        // Packet boundaries are internal to this decoder. Reporting a zero-length
        // frame after exhausting a packet prevents Rodio's UniformSourceIterator
        // from calling next() again to decode the following packet.
        None
    }

    #[inline]
    fn channels(&self) -> u16 {
        self.spec.channels.count().max(1) as u16
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        self.spec.rate.max(1)
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.seek_to_secs(pos.as_secs_f64())
            .map(|_| ())
            .map_err(|_| SeekError::NotSupported {
                underlying_source: "SymphoniaSource",
            })
    }
}

struct PlaybackControls {
    paused: AtomicBool,
    stopped: AtomicBool,
    ended: AtomicBool,
    volume_bits: AtomicU32,
    normalization_gain_bits: AtomicU32,
    position_bits: AtomicU64,
    has_seek: AtomicBool,
    seek_req: Mutex<Option<(f64, SyncSender<Result<f64, String>>)>>,
}

impl PlaybackControls {
    fn new(volume: f32, initial_pos: f64, normalization_gain: f32) -> Arc<Self> {
        Arc::new(Self {
            paused: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.5).to_bits()),
            normalization_gain_bits: AtomicU32::new(normalization_gain.to_bits()),
            position_bits: AtomicU64::new(initial_pos.max(0.0).to_bits()),
            has_seek: AtomicBool::new(false),
            seek_req: Mutex::new(None),
        })
    }

    fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
    }

    fn set_volume(&self, volume: f32) {
        self.volume_bits
            .store(volume.clamp(0.0, 1.5).to_bits(), Ordering::Release);
    }

    fn position_secs(&self) -> f64 {
        f64::from_bits(self.position_bits.load(Ordering::Acquire))
    }

    fn is_ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }
}

struct PlaybackSource {
    decoder: SymphoniaSource,
    controls: Arc<PlaybackControls>,
    equalizer: EqualizerProcessor,
    analyzer: AudioAnalyzer,
    normalization_enabled: Arc<AtomicBool>,
    normalization_gain: f32,
    normalization_smoothing: f32,
    limiter_gain: f32,
    remaining_paused_samples: u16,
    samples_since_pos_sync: u32,
    channel_index: usize,
}

impl PlaybackSource {
    fn new(
        decoder: SymphoniaSource,
        volume: f32,
        equalizer_settings: Arc<EqualizerSettings>,
        visualization: Arc<SharedAudioAnalysis>,
        normalization_enabled: Arc<AtomicBool>,
        initial_normalization_gain: f32,
    ) -> (Self, Arc<PlaybackControls>) {
        let initial_pos = decoder.current_position_secs();
        let sample_rate = decoder.sample_rate();
        let analyzer = AudioAnalyzer::new(sample_rate, decoder.channels(), visualization);
        let equalizer =
            EqualizerProcessor::new(sample_rate, decoder.channels(), equalizer_settings);
        let controls = PlaybackControls::new(volume, initial_pos, initial_normalization_gain);
        let source = Self {
            decoder,
            controls: Arc::clone(&controls),
            equalizer,
            analyzer,
            normalization_enabled,
            normalization_gain: initial_normalization_gain,
            normalization_smoothing: 1.0 - (-1.0 / (sample_rate.max(1) as f32 * 0.25)).exp(),
            limiter_gain: 1.0,
            remaining_paused_samples: 0,
            samples_since_pos_sync: 0,
            channel_index: 0,
        };
        (source, controls)
    }

    fn process_pending_seek(&mut self) {
        if !self.controls.has_seek.swap(false, Ordering::AcqRel) {
            return;
        }
        let pending = lock_unpoisoned(&self.controls.seek_req).take();
        if let Some((target_secs, reply)) = pending {
            let res = self.decoder.seek_to_secs(target_secs);
            if let Ok(actual) = res {
                self.controls
                    .position_bits
                    .store(actual.to_bits(), Ordering::Release);
                self.remaining_paused_samples = 0;
                self.channel_index = 0;
            }
            let _ = reply.send(res);
        }
    }
}

impl Iterator for PlaybackSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        if self.controls.stopped.load(Ordering::Acquire) {
            return None;
        }

        self.process_pending_seek();

        if self.remaining_paused_samples > 0 {
            self.remaining_paused_samples -= 1;
            return Some(0.0);
        }

        if self.controls.paused.load(Ordering::Acquire) {
            let channels = self.decoder.channels().max(1);
            self.remaining_paused_samples = channels - 1;
            return Some(0.0);
        }

        match self.decoder.next() {
            Some(sample) => {
                let sample = self.equalizer.process_sample(sample, self.channel_index);
                let normalization_active = self.normalization_enabled.load(Ordering::Acquire);
                let target_normalization_gain = if normalization_active {
                    f32::from_bits(
                        self.controls
                            .normalization_gain_bits
                            .load(Ordering::Relaxed),
                    )
                } else {
                    1.0
                };
                self.normalization_gain += (target_normalization_gain - self.normalization_gain)
                    * self.normalization_smoothing;
                let vol = f32::from_bits(self.controls.volume_bits.load(Ordering::Relaxed));
                let normalized_sample = sample * self.normalization_gain * vol;
                let target_limiter_gain = if normalization_active && normalized_sample.abs() > 0.98
                {
                    0.98 / normalized_sample.abs()
                } else {
                    1.0
                };
                if target_limiter_gain < self.limiter_gain {
                    self.limiter_gain = target_limiter_gain;
                } else {
                    self.limiter_gain +=
                        (target_limiter_gain - self.limiter_gain) * self.normalization_smoothing;
                }
                let output_sample = normalized_sample * self.limiter_gain;
                self.analyzer
                    .process_sample(output_sample, self.channel_index);
                self.channel_index =
                    (self.channel_index + 1) % usize::from(self.decoder.channels().max(1));
                self.samples_since_pos_sync += 1;
                if self.samples_since_pos_sync >= 512 {
                    self.samples_since_pos_sync = 0;
                    let pos = self.decoder.current_position_secs();
                    self.controls
                        .position_bits
                        .store(pos.to_bits(), Ordering::Release);
                }
                Some(output_sample)
            }
            None => {
                let pos = self.decoder.current_position_secs();
                self.controls
                    .position_bits
                    .store(pos.to_bits(), Ordering::Release);
                self.controls.ended.store(true, Ordering::Release);
                None
            }
        }
    }
}

impl Source for PlaybackSource {
    #[inline]
    fn current_frame_len(&self) -> Option<usize> {
        self.decoder.current_frame_len()
    }

    #[inline]
    fn channels(&self) -> u16 {
        self.decoder.channels()
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        self.decoder.sample_rate()
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.decoder.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let res = self.decoder.try_seek(pos);
        if res.is_ok() {
            let pos_secs = self.decoder.current_position_secs();
            self.controls
                .position_bits
                .store(pos_secs.to_bits(), Ordering::Release);
            self.channel_index = 0;
            self.remaining_paused_samples = 0;
        }
        res
    }
}

struct AudioOutput {
    _stream: cpal::Stream,
    mixer: Arc<DynamicMixerController<f32>>,
    stream_alive: Arc<AtomicBool>,
    _callback_ticks: Arc<AtomicU64>,
    last_error: Arc<Mutex<Option<String>>>,
}

fn output_device_id(name: &str, index: usize) -> String {
    let _ = index;
    format!("name:{name}")
}

fn find_output_device(device_id: &str) -> Result<(cpal::Device, String), String> {
    let host = cpal::default_host();
    let default_name = host
        .default_output_device()
        .and_then(|device| device.name().ok());
    let devices = host
        .output_devices()
        .map_err(|e| format!("Could not enumerate audio output devices: {e}"))?;

    for (index, device) in devices.enumerate() {
        let name = device
            .name()
            .unwrap_or_else(|_| format!("Unnamed device {}", index + 1));
        let is_default = default_name.as_deref() == Some(name.as_str());
        if device_id == "__default__" && is_default || device_id == output_device_id(&name, index) {
            return Ok((device, name));
        }
    }

    Err(format!(
        "Audio output device is unavailable or disconnected (ID: {device_id})"
    ))
}

impl AudioOutput {
    fn try_default() -> Result<Self, String> {
        let host = cpal::default_host();
        let mut errors: Vec<String> = Vec::new();

        if let Some(default_dev) = host.default_output_device() {
            match Self::try_from_device(&default_dev) {
                Ok(out) => return Ok(out),
                Err(e) => {
                    let name = default_dev.name().unwrap_or_else(|_| "default".to_string());
                    errors.push(format!("{name}: {e}"));
                }
            }
        } else {
            errors.push("No default audio output device reported by OS".to_string());
        }

        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                match Self::try_from_device(&dev) {
                    Ok(out) => return Ok(out),
                    Err(e) => {
                        let name = dev.name().unwrap_or_else(|_| "unknown".to_string());
                        errors.push(format!("{name}: {e}"));
                    }
                }
            }
        }

        Err(format!(
            "Could not initialize audio output device ({})",
            errors.join("; ")
        ))
    }

    fn try_from_device(device: &cpal::Device) -> Result<Self, String> {
        if let Ok(default_cfg) = device.default_output_config() {
            if let Ok(out) = Self::build_with_config(device, default_cfg) {
                return Ok(out);
            }
        }

        let mut supported: Vec<_> = device
            .supported_output_configs()
            .map_err(|e| format!("failed to query supported configs: {e}"))?
            .collect();
        supported.sort_by(|a, b| b.cmp_default_heuristics(a));

        let mut last_err = "no supported output configuration worked".to_string();
        for range in supported {
            let max_rate = range.max_sample_rate();
            let min_rate = range.min_sample_rate();
            let mut candidates = vec![range.with_max_sample_rate()];
            for preferred in [cpal::SampleRate(48_000), cpal::SampleRate(44_100)] {
                if preferred < max_rate && preferred > min_rate {
                    candidates.push(range.with_sample_rate(preferred));
                }
            }
            candidates.push(range.with_sample_rate(min_rate));

            for cfg in candidates {
                match Self::build_with_config(device, cfg) {
                    Ok(out) => return Ok(out),
                    Err(e) => last_err = e,
                }
            }
        }

        Err(last_err)
    }

    fn build_with_config(
        device: &cpal::Device,
        config: SupportedStreamConfig,
    ) -> Result<Self, String> {
        let (mixer_tx, mut mixer_rx) =
            dynamic_mixer::mixer::<f32>(config.channels(), config.sample_rate().0);
        let stream_alive = Arc::new(AtomicBool::new(true));
        let callback_ticks = Arc::new(AtomicU64::new(0));
        let last_error = Arc::new(Mutex::new(None));

        let err_alive = Arc::clone(&stream_alive);
        let err_store = Arc::clone(&last_error);
        let error_callback = move |err: cpal::StreamError| {
            let msg = err.to_string();
            log::error!("Audio output stream error: {msg}");
            *lock_unpoisoned(&err_store) = Some(msg);
            err_alive.store(false, Ordering::Release);
        };

        let ticks = Arc::clone(&callback_ticks);
        let stream_cfg = config.config();
        let stream = match config.sample_format() {
            SampleFormat::F32 => device.build_output_stream::<f32, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().unwrap_or(0.0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::F64 => device.build_output_stream::<f64, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().map(CpalSample::from_sample).unwrap_or(0.0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::I8 => device.build_output_stream::<i8, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().map(CpalSample::from_sample).unwrap_or(0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream::<i16, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().map(CpalSample::from_sample).unwrap_or(0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::I32 => device.build_output_stream::<i32, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().map(CpalSample::from_sample).unwrap_or(0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::I64 => device.build_output_stream::<i64, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx.next().map(CpalSample::from_sample).unwrap_or(0);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::U8 => device.build_output_stream::<u8, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx
                            .next()
                            .map(CpalSample::from_sample)
                            .unwrap_or(u8::MAX / 2);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::U16 => device.build_output_stream::<u16, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx
                            .next()
                            .map(CpalSample::from_sample)
                            .unwrap_or(u16::MAX / 2);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::U32 => device.build_output_stream::<u32, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx
                            .next()
                            .map(CpalSample::from_sample)
                            .unwrap_or(u32::MAX / 2);
                    }
                },
                error_callback,
                None,
            ),
            SampleFormat::U64 => device.build_output_stream::<u64, _, _>(
                &stream_cfg,
                move |data, _| {
                    ticks.fetch_add(1, Ordering::Relaxed);
                    for sample in data.iter_mut() {
                        *sample = mixer_rx
                            .next()
                            .map(CpalSample::from_sample)
                            .unwrap_or(u64::MAX / 2);
                    }
                },
                error_callback,
                None,
            ),
            other => {
                return Err(format!("Unsupported CPAL sample format: {other:?}"));
            }
        }
        .map_err(|e| format!("Failed to build output stream: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start output stream: {e}"))?;

        Ok(Self {
            _stream: stream,
            mixer: mixer_tx,
            stream_alive,
            _callback_ticks: callback_ticks,
            last_error,
        })
    }

    fn is_alive(&self) -> bool {
        self.stream_alive.load(Ordering::Acquire)
    }

    fn last_error(&self) -> Option<String> {
        lock_unpoisoned(&self.last_error).clone()
    }
}

struct EngineWorker {
    output: Option<AudioOutput>,
    active_controls: Option<Arc<PlaybackControls>>,
    active_path: Option<String>,
    active_gen: u64,
    last_known_pos: f64,
    current_volume: f32,
    selected_device_id: Option<String>,
    active_device_name: Option<String>,
    output_retry_ticks: u32,
    equalizer_settings: Arc<EqualizerSettings>,
    visualization: Arc<SharedAudioAnalysis>,
    normalization_enabled: Arc<AtomicBool>,
    normalization_cache: Arc<Mutex<HashMap<String, f32>>>,
    normalization_in_flight: Arc<Mutex<HashSet<String>>>,
    shared: Arc<Mutex<SharedStatus>>,
}

impl EngineWorker {
    fn new(
        shared: Arc<Mutex<SharedStatus>>,
        equalizer_settings: Arc<EqualizerSettings>,
        visualization: Arc<SharedAudioAnalysis>,
        normalization_enabled: Arc<AtomicBool>,
        normalization_cache: Arc<Mutex<HashMap<String, f32>>>,
        normalization_in_flight: Arc<Mutex<HashSet<String>>>,
    ) -> Self {
        Self {
            output: None,
            active_controls: None,
            active_path: None,
            active_gen: 0,
            last_known_pos: 0.0,
            current_volume: 1.0,
            selected_device_id: None,
            active_device_name: None,
            output_retry_ticks: 0,
            equalizer_settings,
            visualization,
            normalization_enabled,
            normalization_cache,
            normalization_in_flight,
            shared,
        }
    }

    fn ensure_output(&mut self) -> Result<&AudioOutput, String> {
        let needs_recreate = self
            .output
            .as_ref()
            .map(|out| !out.is_alive())
            .unwrap_or(true);

        if needs_recreate {
            let open_started = Instant::now();
            if let Some(dead) = self.output.take() {
                if let Some(err) = dead.last_error() {
                    log::warn!("Recreating audio output after stream error: {err}");
                }
            }
            let selected_output = match self.selected_device_id.as_deref() {
                Some("__default__") | None => AudioOutput::try_default().map(|output| {
                    let name = cpal::default_host()
                        .default_output_device()
                        .and_then(|device| device.name().ok());
                    (output, name)
                }),
                Some(id) => find_output_device(id).and_then(|(device, name)| {
                    AudioOutput::try_from_device(&device)
                        .map(|output| (output, Some(name.clone())))
                        .map_err(|error| {
                            format!("Audio output device '{name}' is unavailable: {error}")
                        })
                }),
            };
            let (output, name) = match selected_output {
                Ok(selected) => selected,
                Err(selection_error)
                    if self
                        .selected_device_id
                        .as_deref()
                        .is_some_and(|id| id != "__default__") =>
                {
                    log::warn!(
                        "{selection_error}; using a working system audio output and retaining the saved preference"
                    );
                    let output = AudioOutput::try_default().map_err(|fallback_error| {
                        format!(
                            "{selection_error}; system default output also failed: {fallback_error}"
                        )
                    })?;
                    let name = cpal::default_host()
                        .default_output_device()
                        .and_then(|device| device.name().ok());
                    (output, name)
                }
                Err(error) => return Err(error),
            };
            self.output = Some(output);
            self.active_device_name = name;
            if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                log::info!("perf audio output_stream_opened {:.2}ms", open_started.elapsed().as_secs_f64() * 1000.0);
            }
        }

        self.output
            .as_ref()
            .ok_or_else(|| "Audio output device is unavailable".to_string())
    }

    fn output_state(&self) -> Result<AudioOutputState, String> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|device| device.name().ok());
        let mut devices = Vec::new();

        match host.output_devices() {
            Ok(output_devices) => {
                for (index, device) in output_devices.enumerate() {
                    let name = device
                        .name()
                        .unwrap_or_else(|_| format!("Unnamed device {}", index + 1));
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    let is_available = device
                        .supported_output_configs()
                        .map(|mut configs| configs.next().is_some())
                        .unwrap_or(false);
                    devices.push(AudioOutputDevice {
                        id: output_device_id(&name, index),
                        name,
                        is_default,
                        is_available,
                    });
                }
            }
            Err(error) => {
                return Err(format!("Could not enumerate audio output devices: {error}"));
            }
        }

        if devices.is_empty() {
            return Err("No audio output devices are available. Connect headphones or speakers, then refresh.".to_string());
        }

        let selected_device_name = self.selected_device_id.as_deref().and_then(|id| {
            if id == "__default__" {
                default_name.clone()
            } else {
                devices
                    .iter()
                    .find(|device| device.id == id)
                    .map(|device| device.name.clone())
            }
        });

        Ok(AudioOutputState {
            devices,
            selected_device_id: self.selected_device_id.clone(),
            selected_device_name,
            active_device_name: self.active_device_name.clone(),
        })
    }

    fn handle_set_output_device(
        &mut self,
        device_id: Option<String>,
    ) -> Result<AudioOutputState, String> {
        let normalized = device_id.filter(|id| !id.trim().is_empty());
        let set_started = Instant::now();

        if normalized == self.selected_device_id
            && (self.active_path.is_none()
                || self.output.as_ref().is_some_and(|output| output.is_alive()))
        {
            let state = self.output_state();
            if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                log::info!("perf audio set_output_device noop in {:.2}ms", set_started.elapsed().as_secs_f64() * 1000.0);
            }
            return state;
        }

        let previous_position = self
            .active_controls
            .as_ref()
            .map(|controls| controls.position_secs())
            .unwrap_or(self.last_known_pos);
        let was_playing = lock_unpoisoned(&self.shared).is_playing;
        let active_path = self.active_path.clone();
        let duration_hint = Some(lock_unpoisoned(&self.shared).duration);

        self.selected_device_id = normalized.clone();
        self.output = None;
        self.stop_active();

        if let Some(path) = active_path {
            match self.open_and_attach(
                &path,
                if previous_position > 0.05 {
                    Some(previous_position)
                } else {
                    None
                },
                !was_playing,
                duration_hint,
            ) {
                Ok(_) => {}
                Err(error) => {
                    let mut st = lock_unpoisoned(&self.shared);
                    st.is_playing = false;
                    st.error = Some(error.clone());
                    return Err(format!(
                        "{error}. The previous playback position was preserved."
                    ));
                }
            }
        }

        let resolved = self.output_state();
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
            log::info!("perf audio set_output_device done in {:.2}ms", set_started.elapsed().as_secs_f64() * 1000.0);
        }
        resolved
    }

    fn open_and_attach(
        &mut self,
        path: &str,
        seek_secs: Option<f64>,
        start_paused: bool,
        duration_hint: Option<f64>,
    ) -> Result<(f64, f64), String> {
        let mut decoder = SymphoniaSource::open(Path::new(path))?;

        let detected_dur = decoder
            .total_duration()
            .map(|d| d.as_secs_f64())
            .filter(|&d| d.is_finite() && d > 0.0)
            .or_else(|| duration_hint.filter(|&d| d.is_finite() && d > 0.0))
            .unwrap_or(0.0);

        let landed_pos = if let Some(target) = seek_secs {
            if target > 0.05 {
                decoder.seek_to_secs(target)?
            } else {
                0.0
            }
        } else {
            0.0
        };

        let cached_gain = lock_unpoisoned(&self.normalization_cache)
            .get(path)
            .copied();
        let initial_gain = cached_gain.unwrap_or(1.0);
        let (source, controls) = PlaybackSource::new(
            decoder,
            self.current_volume,
            Arc::clone(&self.equalizer_settings),
            Arc::clone(&self.visualization),
            Arc::clone(&self.normalization_enabled),
            initial_gain,
        );
        if start_paused {
            controls.set_paused(true);
        }

        self.ensure_output()?.mixer.add(source);
        let analysis_controls = Arc::clone(&controls);
        self.active_controls = Some(controls);
        self.active_path = Some(path.to_string());
        self.last_known_pos = landed_pos;

        if self.normalization_enabled.load(Ordering::Acquire) {
            self.start_normalization_analysis(path, analysis_controls);
        }

        Ok((detected_dur, landed_pos))
    }

    fn stop_active(&mut self) {
        if let Some(old) = self.active_controls.take() {
            old.stop();
        }
        self.last_known_pos = 0.0;
    }

    fn handle_play(
        &mut self,
        raw_path: String,
        volume: f32,
        duration_hint: Option<f64>,
        origin: Option<Instant>,
    ) -> Result<f64, String> {
        let cmd_received = Instant::now();
        self.stop_active();
        self.current_volume = volume.clamp(0.0, 1.5);

        let clean_path = normalize_path(&raw_path);
        if clean_path.is_empty() {
            return Err("No audio file path was provided".to_string());
        }

        let attach_started = Instant::now();
        let attach_result = self.open_and_attach(&clean_path, None, false, duration_hint);
        if let Some(origin) = origin {
            if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                log::info!(
                    "perf audio sink_started open_attach={:.2}ms dispatch_to_sink={:.2}ms path={}",
                    attach_started.elapsed().as_secs_f64() * 1000.0,
                    origin.elapsed().as_secs_f64() * 1000.0,
                    clean_path
                );
            }
        }
        let (detected_dur, _) = attach_result?;

        {
            let mut st = lock_unpoisoned(&self.shared);
            st.generation += 1;
            self.active_gen = st.generation;
            st.is_playing = true;
            st.duration = detected_dur;
            st.ended = false;
            st.error = None;
            st.path = Some(clean_path);
        }

        Ok(detected_dur)
    }

    fn handle_pause(&mut self) -> Result<(), String> {
        if let Some(ref controls) = self.active_controls {
            controls.set_paused(true);
            self.last_known_pos = controls.position_secs();
        }
        let mut st = lock_unpoisoned(&self.shared);
        st.is_playing = false;
        Ok(())
    }

    fn handle_resume(&mut self) -> Result<(), String> {
        let needs_stream_recovery = self.output.as_ref().map(|o| !o.is_alive()).unwrap_or(false);

        if needs_stream_recovery {
            if let Some(path) = self.active_path.clone() {
                let resume_pos = self.last_known_pos;
                let duration_hint = Some(lock_unpoisoned(&self.shared).duration);
                self.stop_active();
                self.open_and_attach(&path, Some(resume_pos), false, duration_hint)?;
                let mut st = lock_unpoisoned(&self.shared);
                st.is_playing = true;
                st.ended = false;
                st.error = None;
                return Ok(());
            }
        }

        if let Some(ref controls) = self.active_controls {
            if controls.is_ended() {
                return Err("Track has already ended".to_string());
            }
            controls.set_paused(false);
        }
        let mut st = lock_unpoisoned(&self.shared);
        if !st.ended {
            st.is_playing = true;
            st.error = None;
        }
        Ok(())
    }

    fn handle_stop(&mut self) -> Result<(), String> {
        self.stop_active();
        let mut st = lock_unpoisoned(&self.shared);
        st.is_playing = false;
        st.ended = false;
        st.error = None;
        Ok(())
    }

    fn handle_seek(&mut self, position_secs: f64) -> Result<f64, String> {
        let target = position_secs.max(0.0);

        let can_seek_live = self
            .active_controls
            .as_ref()
            .map(|c| !c.is_ended())
            .unwrap_or(false)
            && self.output.as_ref().map(|o| o.is_alive()).unwrap_or(false);

        if can_seek_live {
            if let Some(ref controls) = self.active_controls {
                let (reply_tx, reply_rx) = mpsc::sync_channel(1);
                {
                    let mut slot = lock_unpoisoned(&controls.seek_req);
                    *slot = Some((target, reply_tx));
                    controls.has_seek.store(true, Ordering::Release);
                }

                match reply_rx.recv_timeout(SEEK_CALLBACK_TIMEOUT) {
                    Ok(Ok(landed)) => {
                        self.last_known_pos = landed;
                        return Ok(landed);
                    }
                    Ok(Err(err)) => return Err(err),
                    Err(_) => {
                        // Audio callback did not respond in time (e.g., OS stream stalled/invalidated);
                        // fall through to reopen and seek cleanly.
                        log::warn!(
                            "Seek callback timed out; reopening audio stream at {target:.2}s"
                        );
                    }
                }
            }
        }

        let Some(path) = self.active_path.clone() else {
            self.last_known_pos = target;
            return Ok(target);
        };

        let (was_playing, duration_hint) = {
            let st = lock_unpoisoned(&self.shared);
            (st.is_playing, Some(st.duration))
        };

        // Force fresh stream if dead
        if self.output.as_ref().map(|o| !o.is_alive()).unwrap_or(false) {
            self.output = None;
        }

        self.stop_active();
        let (_, landed) = self.open_and_attach(&path, Some(target), !was_playing, duration_hint)?;

        {
            let mut st = lock_unpoisoned(&self.shared);
            st.ended = false;
            st.error = None;
        }

        Ok(landed)
    }

    fn handle_set_volume(&mut self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.5);
        self.current_volume = clamped;
        if let Some(ref controls) = self.active_controls {
            controls.set_volume(clamped);
        }
    }

    fn start_normalization_analysis(&self, path: &str, controls: Arc<PlaybackControls>) {
        if let Some(gain) = lock_unpoisoned(&self.normalization_cache)
            .get(path)
            .copied()
        {
            controls
                .normalization_gain_bits
                .store(gain.to_bits(), Ordering::Release);
            return;
        }

        if !lock_unpoisoned(&self.normalization_in_flight).insert(path.to_string()) {
            return;
        }

        let analysis_path = path.to_string();
        let cache = Arc::clone(&self.normalization_cache);
        let in_flight = Arc::clone(&self.normalization_in_flight);
        let spawn = thread::Builder::new()
            .name("aurora-track-normalization".to_string())
            .spawn(move || {
                let analysis = SymphoniaSource::open(Path::new(&analysis_path))
                    .map(crate::audio_normalization::gain_for_samples);
                match analysis {
                    Ok(gain) => {
                        let mut gains = lock_unpoisoned(&cache);
                        if gains.len() >= MAX_NORMALIZATION_CACHE_ENTRIES
                            && !gains.contains_key(&analysis_path)
                        {
                            gains.clear();
                        }
                        gains.insert(analysis_path.clone(), gain);
                        controls
                            .normalization_gain_bits
                            .store(gain.to_bits(), Ordering::Release);
                    }
                    Err(error) => {
                        log::warn!(
                            "Could not analyze track loudness for '{}': {error}",
                            analysis_path
                        );
                    }
                }
                lock_unpoisoned(&in_flight).remove(&analysis_path);
            });
        if let Err(error) = spawn {
            lock_unpoisoned(&self.normalization_in_flight).remove(path);
            log::warn!("Could not start track loudness analysis: {error}");
        }
    }

    fn handle_set_normalization_enabled(&self, enabled: bool) {
        self.normalization_enabled.store(enabled, Ordering::Release);
        if enabled {
            if let (Some(path), Some(controls)) =
                (self.active_path.as_deref(), self.active_controls.as_ref())
            {
                self.start_normalization_analysis(path, Arc::clone(controls));
            }
        }
    }

    fn current_position(&mut self) -> f64 {
        if let Some(ref controls) = self.active_controls {
            let p = controls.position_secs();
            self.last_known_pos = p;
            p
        } else {
            self.last_known_pos
        }
    }

    fn poll_tick(&mut self) {
        self.output_retry_ticks = self.output_retry_ticks.wrapping_add(1);
        if self.output_retry_ticks.is_multiple_of(50) {
            if let Some(desired_id) = self.selected_device_id.clone() {
                if desired_id != "__default__" {
                    if find_output_device(&desired_id).is_ok() {
                        let desired_name =
                            find_output_device(&desired_id).ok().map(|(_, name)| name);
                        if desired_name.as_deref() != self.active_device_name.as_deref() {
                            let pos = self.last_known_pos;
                            let was_playing = lock_unpoisoned(&self.shared).is_playing;
                            let dur_hint = Some(lock_unpoisoned(&self.shared).duration);
                            if let Some(path) = self.active_path.clone() {
                                self.output = None;
                                self.stop_active();
                                if let Ok(_) =
                                    self.open_and_attach(&path, Some(pos), !was_playing, dur_hint)
                                {
                                    log::info!("Reconnected selected audio output device");
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(ref controls) = self.active_controls {
            if controls.is_ended() {
                self.last_known_pos = controls.position_secs();
                let mut st = lock_unpoisoned(&self.shared);
                if st.generation == self.active_gen && st.is_playing && !st.ended {
                    st.is_playing = false;
                    st.ended = true;
                }
                return;
            }
            self.last_known_pos = controls.position_secs();
        }

        // If the OS audio stream died mid-playback (common on Windows WASAPI device changes),
        // automatically recover onto the current default output device.
        let stream_dead = self.output.as_ref().map(|o| !o.is_alive()).unwrap_or(false);
        if stream_dead {
            let is_playing = lock_unpoisoned(&self.shared).is_playing;
            let dead_err = self.output.as_ref().and_then(|o| o.last_error());
            self.output = None;

            if is_playing {
                if let Some(path) = self.active_path.clone() {
                    let pos = self.last_known_pos;
                    let dur_hint = Some(lock_unpoisoned(&self.shared).duration);
                    self.stop_active();
                    match self.open_and_attach(&path, Some(pos), false, dur_hint) {
                        Ok(_) => {
                            log::info!("Recovered audio stream at {pos:.2}s");
                        }
                        Err(recover_err) => {
                            let had_selected_device = self.selected_device_id.is_some()
                                && self.selected_device_id.as_deref() != Some("__default__");
                            if had_selected_device {
                                log::warn!(
                                    "Selected output disconnected; falling back to system default"
                                );
                                let desired_device = self.selected_device_id.clone();
                                self.selected_device_id = Some("__default__".to_string());
                                self.output = None;
                                if let Ok(_) =
                                    self.open_and_attach(&path, Some(pos), false, dur_hint)
                                {
                                    log::info!("Recovered audio stream on system default output");
                                    self.output_retry_ticks = 0;
                                    self.selected_device_id = desired_device;
                                    return;
                                }
                                self.selected_device_id = desired_device;
                            }
                            let detail = dead_err
                                .map(|e| format!("{e}; recovery failed: {recover_err}"))
                                .unwrap_or(recover_err);
                            let mut st = lock_unpoisoned(&self.shared);
                            st.is_playing = false;
                            st.error = Some(detail);
                        }
                    }
                }
            }
        }
    }
}

fn run_worker(
    rx: Receiver<AudioCommand>,
    shared: Arc<Mutex<SharedStatus>>,
    equalizer_settings: Arc<EqualizerSettings>,
    visualization: Arc<SharedAudioAnalysis>,
    normalization_enabled: Arc<AtomicBool>,
    normalization_cache: Arc<Mutex<HashMap<String, f32>>>,
    normalization_in_flight: Arc<Mutex<HashSet<String>>>,
) {
    let mut worker = EngineWorker::new(
        shared,
        equalizer_settings,
        visualization,
        normalization_enabled,
        normalization_cache,
        normalization_in_flight,
    );

    loop {
        match rx.recv_timeout(POLL_INTERVAL) {
            Ok(cmd) => match cmd {
                AudioCommand::Play {
                    path,
                    volume,
                    duration_hint,
                    origin,
                    reply,
                } => {
                    if let Some(origin) = origin {
                        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                            log::info!("perf audio cmd_received {:.2}ms", origin.elapsed().as_secs_f64() * 1000.0);
                        }
                    }
                    let res = worker.handle_play(path, volume, duration_hint, origin);
                    let _ = reply.send(res);
                }
                AudioCommand::Pause(reply) => {
                    let _ = reply.send(worker.handle_pause());
                }
                AudioCommand::Resume(reply) => {
                    let _ = reply.send(worker.handle_resume());
                }
                AudioCommand::Stop(reply) => {
                    let _ = reply.send(worker.handle_stop());
                }
                AudioCommand::Seek {
                    position_secs,
                    reply,
                } => {
                    let _ = reply.send(worker.handle_seek(position_secs));
                }
                AudioCommand::SetVolume(vol) => {
                    worker.handle_set_volume(vol);
                }
                AudioCommand::SetNormalizationEnabled(enabled) => {
                    worker.handle_set_normalization_enabled(enabled);
                }
                AudioCommand::ListOutputDevices(reply) => {
                    let _ = reply.send(worker.output_state());
                }
                AudioCommand::SetOutputDevice { device_id, reply } => {
                    let _ = reply.send(worker.handle_set_output_device(device_id));
                }
                AudioCommand::SetSelectedDevice(device_id) => {
                    worker.selected_device_id = device_id.filter(|id| !id.trim().is_empty());
                }
                AudioCommand::GetPosition(reply) => {
                    worker.poll_tick();
                    let _ = reply.send(worker.current_position());
                }
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {
                worker.poll_tick();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                worker.stop_active();
                break;
            }
        }
    }
}

impl AudioEngineState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let shared = Arc::new(Mutex::new(SharedStatus {
            is_playing: false,
            duration: 0.0,
            ended: false,
            path: None,
            error: None,
            generation: 0,
        }));
        let shared_thread = Arc::clone(&shared);
        let equalizer_settings = Arc::new(EqualizerSettings::default());
        let worker_equalizer_settings = Arc::clone(&equalizer_settings);
        let visualization = Arc::new(SharedAudioAnalysis::default());
        let worker_visualization = Arc::clone(&visualization);
        let normalization_enabled = Arc::new(AtomicBool::new(false));
        let worker_normalization_enabled = Arc::clone(&normalization_enabled);
        let normalization_cache = Arc::new(Mutex::new(HashMap::new()));
        let worker_normalization_cache = Arc::clone(&normalization_cache);
        let normalization_in_flight = Arc::new(Mutex::new(HashSet::new()));
        let worker_normalization_in_flight = Arc::clone(&normalization_in_flight);

        thread::Builder::new()
            .name("aurora-audio-engine".to_string())
            .spawn(move || {
                run_worker(
                    rx,
                    shared_thread,
                    worker_equalizer_settings,
                    worker_visualization,
                    worker_normalization_enabled,
                    worker_normalization_cache,
                    worker_normalization_in_flight,
                )
            })
            .expect("failed to spawn Aurora audio engine thread");

        Self {
            tx,
            shared,
            equalizer_settings,
            visualization,
        }
    }
}

pub fn audio_play(
    state: &AudioEngineState,
    path: String,
    volume: Option<f32>,
    duration_hint: Option<f64>,
) -> Result<f64, String> {
    audio_play_timed(state, path, volume, duration_hint, None)
}

pub fn audio_play_request(
    state: &AudioEngineState,
    path: String,
    volume: Option<f32>,
    duration_hint: Option<f64>,
    origin: Option<Instant>,
) -> Result<mpsc::Receiver<Result<f64, String>>, String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Play {
            path,
            volume: volume.unwrap_or(1.0),
            duration_hint,
            origin,
            reply: reply_tx,
        })
        .map_err(|_| "Audio engine worker thread has stopped".to_string())?;
    if let Some(origin) = origin {
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
            log::info!("perf audio cmd_sent {:.2}ms", origin.elapsed().as_secs_f64() * 1000.0);
        }
    }
    Ok(reply_rx)
}

pub fn wait_audio_play_reply(
    reply_rx: mpsc::Receiver<Result<f64, String>>,
) -> Result<f64, String> {
    reply_rx
        .recv_timeout(COMMAND_TIMEOUT)
        .map_err(|_| "Timed out while initializing audio playback".to_string())?
}

pub fn audio_play_timed(
    state: &AudioEngineState,
    path: String,
    volume: Option<f32>,
    duration_hint: Option<f64>,
    origin: Option<Instant>,
) -> Result<f64, String> {
    let reply_rx = audio_play_request(state, path, volume, duration_hint, origin)?;
    wait_audio_play_reply(reply_rx)
}

pub fn audio_pause_send(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, _reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Pause(reply_tx))
        .map_err(|_| "Failed to send Pause command to audio engine".to_string())
}

pub fn audio_resume_send(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, _reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Resume(reply_tx))
        .map_err(|_| "Failed to send Resume command to audio engine".to_string())
}

pub fn audio_stop_send(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, _reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Stop(reply_tx))
        .map_err(|_| "Failed to send Stop command to audio engine".to_string())
}

pub fn audio_restore_output_device(
    state: &AudioEngineState,
    device_id: Option<String>,
) -> Result<(), String> {
    state
        .tx
        .send(AudioCommand::SetSelectedDevice(device_id))
        .map_err(|_| "Failed to send selected audio device to audio engine".to_string())
}

pub fn audio_pause(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Pause(reply_tx))
        .map_err(|_| "Failed to send Pause command to audio engine".to_string())?;
    reply_rx
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Timed out while pausing audio".to_string())?
}

pub fn audio_resume(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Resume(reply_tx))
        .map_err(|_| "Failed to send Resume command to audio engine".to_string())?;
    reply_rx
        .recv_timeout(COMMAND_TIMEOUT)
        .map_err(|_| "Timed out while resuming audio".to_string())?
}

pub fn audio_stop(state: &AudioEngineState) -> Result<(), String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Stop(reply_tx))
        .map_err(|_| "Failed to send Stop command to audio engine".to_string())?;
    reply_rx
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Timed out while stopping audio".to_string())?
}

pub fn audio_seek(state: &AudioEngineState, position_secs: f64) -> Result<f64, String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::Seek {
            position_secs,
            reply: reply_tx,
        })
        .map_err(|_| "Failed to send Seek command to audio engine".to_string())?;
    reply_rx
        .recv_timeout(COMMAND_TIMEOUT)
        .map_err(|_| "Timed out while seeking audio".to_string())?
}

pub fn audio_set_volume(state: &AudioEngineState, volume: f32) -> Result<(), String> {
    state
        .tx
        .send(AudioCommand::SetVolume(volume))
        .map_err(|_| "Failed to send SetVolume command to audio engine".to_string())
}

pub fn audio_set_equalizer(
    state: &AudioEngineState,
    enabled: bool,
    gains_db: Vec<f32>,
) -> Result<(), String> {
    let gains = EqualizerSettings::validate_gains(&gains_db)?;
    state.equalizer_settings.update(enabled, &gains);
    Ok(())
}

pub fn audio_set_normalization_enabled(
    state: &AudioEngineState,
    enabled: bool,
) -> Result<(), String> {
    state
        .tx
        .send(AudioCommand::SetNormalizationEnabled(enabled))
        .map_err(|_| "Failed to send normalization setting to audio engine".to_string())
}

pub fn audio_set_visualization_enabled(
    state: &AudioEngineState,
    enabled: bool,
) -> Result<(), String> {
    state.visualization.set_enabled(enabled);
    Ok(())
}

pub fn audio_list_output_devices(
    state: &AudioEngineState,
) -> Result<AudioOutputState, String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::ListOutputDevices(reply_tx))
        .map_err(|_| "Failed to query audio output devices".to_string())?;
    reply_rx
        .recv_timeout(COMMAND_TIMEOUT)
        .map_err(|_| "Timed out while enumerating audio output devices".to_string())?
}

pub fn audio_set_output_device(
    state: &AudioEngineState,
    device_id: Option<String>,
) -> Result<AudioOutputState, String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::SetOutputDevice {
            device_id,
            reply: reply_tx,
        })
        .map_err(|_| "Failed to send output device selection to audio engine".to_string())?;
    reply_rx
        .recv_timeout(COMMAND_TIMEOUT)
        .map_err(|_| "Timed out while switching audio output device".to_string())?
}

pub fn audio_get_state(state: &AudioEngineState) -> Result<AudioPlaybackState, String> {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    state
        .tx
        .send(AudioCommand::GetPosition(reply_tx))
        .map_err(|_| "Failed to query audio playback state".to_string())?;

    let position = reply_rx
        .recv_timeout(Duration::from_millis(500))
        .unwrap_or(0.0);

    let st = lock_unpoisoned(&state.shared);
    let final_pos = if st.ended && st.duration > 0.0 {
        st.duration
    } else {
        position
    };

    Ok(AudioPlaybackState {
        is_playing: st.is_playing,
        position: final_pos,
        duration: st.duration,
        ended: st.ended,
        path: st.path.clone(),
        error: st.error.clone(),
        visualization: if st.is_playing && !st.ended {
            state.visualization.snapshot()
        } else {
            AudioAnalysisData::default()
        },
    })
}

pub fn audio_get_visualization(state: &AudioEngineState) -> AudioAnalysisData {
    let st = lock_unpoisoned(&state.shared);
    if st.is_playing && !st.ended {
        state.visualization.snapshot()
    } else {
        AudioAnalysisData::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_test_wav(path: &Path, sample_rate: u32, duration_secs: u32) {
        let channels: u16 = 2;
        let bits_per_sample: u16 = 16;
        let total_frames = sample_rate * duration_secs;
        let data_bytes = total_frames * channels as u32 * (bits_per_sample as u32 / 8);
        let riff_size = 36 + data_bytes;

        let mut f = File::create(path).expect("create test wav");
        f.write_all(b"RIFF").unwrap();
        f.write_all(&riff_size.to_le_bytes()).unwrap();
        f.write_all(b"WAVE").unwrap();
        f.write_all(b"fmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
        f.write_all(&byte_rate.to_le_bytes()).unwrap();
        let block_align = channels * (bits_per_sample / 8);
        f.write_all(&block_align.to_le_bytes()).unwrap();
        f.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();

        let mut pcm = Vec::with_capacity(data_bytes as usize);
        for i in 0..total_frames {
            let sample = if (i % 100) < 50 { 4000i16 } else { -4000i16 };
            pcm.extend_from_slice(&sample.to_le_bytes());
            pcm.extend_from_slice(&sample.to_le_bytes());
        }
        f.write_all(&pcm).unwrap();
    }

    #[test]
    fn normalizes_windows_asset_and_file_urls() {
        assert_eq!(
            normalize_path("http://asset.localhost/C%3A%5CUsers%5CAlice%5CSong%20Name.mp3"),
            "C:\\Users\\Alice\\Song Name.mp3"
        );
        assert_eq!(
            normalize_path("https://asset.localhost/C%3A%2FUsers%2FAlice%2FSong.flac"),
            "C:/Users/Alice/Song.flac"
        );
        assert_eq!(
            normalize_path("asset://localhost/C:/Users/Alice/Music/track.m4a"),
            "C:/Users/Alice/Music/track.m4a"
        );
        assert_eq!(
            normalize_path("file:///D:/Audio/test%20track.ogg"),
            "D:/Audio/test track.ogg"
        );
        assert_eq!(
            normalize_path("http://asset.localhost/%5C%5C%3F%5CC%3A%5CMusic%5Ca.mp3"),
            "\\\\?\\C:\\Music\\a.mp3"
        );
        assert_eq!(
            normalize_path("C:\\Users\\Alice\\direct.mp3"),
            "C:\\Users\\Alice\\direct.mp3"
        );
        assert_eq!(
            normalize_path("file://fileserver/music/track.wav"),
            "\\\\fileserver\\music\\track.wav"
        );
    }

    #[test]
    fn normalizes_unix_asset_and_file_urls() {
        assert_eq!(
            normalize_path("http://asset.localhost/%2Fhome%2Falice%2FMusic%2FMy%20Song.mp3"),
            "/home/alice/Music/My Song.mp3"
        );
        assert_eq!(
            normalize_path("asset://localhost/home/alice/song.flac"),
            "/home/alice/song.flac"
        );
        assert_eq!(
            normalize_path("file:///home/alice/song%202.ogg"),
            "/home/alice/song 2.ogg"
        );
        assert_eq!(
            normalize_path("/home/alice/direct.mp3"),
            "/home/alice/direct.mp3"
        );
    }

    #[test]
    fn symphonia_source_decodes_duration_and_seeks_safely() {
        let dir = std::env::temp_dir().join(format!("aurora-audio-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("test.wav");
        write_test_wav(&wav_path, 44_100, 3);

        let mut src = SymphoniaSource::open(&wav_path).expect("open wav");
        assert_eq!(src.channels(), 2);
        assert_eq!(src.sample_rate(), 44_100);
        let dur = src.total_duration().expect("duration").as_secs_f64();
        assert!((dur - 3.0).abs() < 0.05, "unexpected duration {dur}");

        // Pull 0.5s of samples
        for _ in 0..(44_100 / 2 * 2) {
            assert!(src.next().is_some());
        }
        assert!((src.current_position_secs() - 0.5).abs() < 0.05);

        // Seek forward to 2.0s and backward to 1.0s
        let pos_fwd = src.seek_to_secs(2.0).expect("seek forward");
        assert!((pos_fwd - 2.0).abs() < 0.1, "landed at {pos_fwd}");

        let pos_back = src.seek_to_secs(1.0).expect("seek backward");
        assert!((pos_back - 1.0).abs() < 0.1, "landed at {pos_back}");

        // Seek beyond end clamps cleanly without panic or error
        let pos_end = src.seek_to_secs(99.0).expect("seek clamp");
        assert!(pos_end <= 3.0 && pos_end >= 2.8, "landed at {pos_end}");

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn playback_source_handles_pause_volume_seek_and_stop() {
        let dir =
            std::env::temp_dir().join(format!("aurora-playback-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("ctrl.wav");
        write_test_wav(&wav_path, 44_100, 2);

        let decoder = SymphoniaSource::open(&wav_path).expect("open wav");
        let (mut pb, controls) = PlaybackSource::new(
            decoder,
            0.5,
            Arc::new(EqualizerSettings::default()),
            Arc::new(SharedAudioAnalysis::default()),
            Arc::new(AtomicBool::new(false)),
            1.0,
        );

        // Verify volume scaling
        let s0 = pb.next().expect("sample");
        assert!(s0.abs() > 0.0 && s0.abs() < 0.2);

        // Verify pause outputs aligned silence without advancing decoder
        controls.set_paused(true);
        let paused_l = pb.next().expect("paused L");
        let paused_r = pb.next().expect("paused R");
        assert_eq!(paused_l, 0.0);
        assert_eq!(paused_r, 0.0);

        // Verify seek works even while paused
        let (tx, rx) = mpsc::sync_channel(1);
        {
            let mut slot = lock_unpoisoned(&controls.seek_req);
            *slot = Some((1.0, tx));
            controls.has_seek.store(true, Ordering::Release);
        }
        assert_eq!(pb.next(), Some(0.0));
        let seeked = rx.recv().unwrap().expect("seek result");
        assert!((seeked - 1.0).abs() < 0.1);
        assert!((controls.position_secs() - 1.0).abs() < 0.1);

        // Verify resume and stop
        controls.set_paused(false);
        assert!(pb.next().is_some());
        controls.stop();
        assert!(pb.next().is_none());

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn playback_source_advances_when_consumed_through_dynamic_mixer() {
        let dir = std::env::temp_dir().join(format!("aurora-mixer-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("mixer.wav");
        write_test_wav(&wav_path, 44_100, 3);

        let decoder = SymphoniaSource::open(&wav_path).expect("open wav");
        let visualization = Arc::new(SharedAudioAnalysis::default());
        let (source, controls) = PlaybackSource::new(
            decoder,
            1.0,
            Arc::new(EqualizerSettings::default()),
            Arc::clone(&visualization),
            Arc::new(AtomicBool::new(false)),
            1.0,
        );
        let (mixer_controller, mut mixer_output) = dynamic_mixer::mixer::<f32>(2, 44_100);
        mixer_controller.add(source);

        let mut received_audio = false;
        for _ in 0..44_100 {
            let sample = mixer_output.next().expect("mixer sample");
            received_audio |= sample.abs() > 0.01;
        }
        assert!(received_audio, "mixer emitted only silence");
        assert!(
            controls.position_secs() >= 0.49,
            "mixer consumption did not advance decoder: {}",
            controls.position_secs()
        );
        assert!(visualization.snapshot().rms > 0.0);

        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        *lock_unpoisoned(&controls.seek_req) = Some((1.5, reply_tx));
        controls.has_seek.store(true, Ordering::Release);
        assert!(mixer_output.next().is_some());
        let landed = reply_rx.recv().expect("seek reply").expect("seek");
        assert!((landed - 1.5).abs() < 0.1, "seek landed at {landed}");
        for _ in 0..8_820 {
            assert!(mixer_output.next().is_some());
        }
        assert!(
            controls.position_secs() >= 1.59,
            "decoder did not resume after seek: {}",
            controls.position_secs()
        );

        drop(mixer_output);
        drop(mixer_controller);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires an available CPAL audio output device"]
    fn selected_output_stream_consumes_and_seeks_playback() {
        let dir = std::env::temp_dir().join(format!("aurora-cpal-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("cpal.wav");
        write_test_wav(&wav_path, 44_100, 3);

        let host = cpal::default_host();
        let (index, device) = host
            .output_devices()
            .expect("enumerate output devices")
            .enumerate()
            .next()
            .expect("at least one output device");
        let name = device.name().expect("device name");
        let device_id = output_device_id(&name, index);

        let shared = Arc::new(Mutex::new(SharedStatus {
            is_playing: false,
            duration: 0.0,
            ended: false,
            path: None,
            error: None,
            generation: 0,
        }));
        let equalizer_settings = Arc::new(EqualizerSettings::default());
        equalizer_settings.update(true, &[0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let mut worker = EngineWorker::new(
            shared,
            equalizer_settings,
            Arc::new(SharedAudioAnalysis::default()),
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(HashMap::new())),
            Arc::new(Mutex::new(HashSet::new())),
        );
        let unavailable_id = "name:temporarily disconnected test output".to_string();
        worker
            .handle_set_output_device(Some(unavailable_id.clone()))
            .expect("remember unavailable output preference");
        worker
            .handle_play(wav_path.to_string_lossy().into_owned(), 1.0, None, None)
            .expect("start playback on fallback output");
        assert_eq!(
            worker.selected_device_id.as_deref(),
            Some(unavailable_id.as_str())
        );

        thread::sleep(Duration::from_millis(500));
        let output = worker.output.as_ref().expect("active output stream");
        assert!(output.is_alive(), "CPAL output stream stopped");
        assert!(
            output._callback_ticks.load(Ordering::Acquire) > 0,
            "CPAL output callback did not run"
        );
        let before_seek = worker.current_position();
        assert!(
            before_seek > 0.2,
            "fallback decoder did not advance through callback: {before_seek}"
        );

        let switch_started = std::time::Instant::now();
        let switched = worker
            .handle_set_output_device(Some(device_id))
            .expect("switch output while playing");
        assert_eq!(switched.active_device_name.as_deref(), Some(name.as_str()));
        let after_switch = worker.current_position();
        let switch_elapsed = switch_started.elapsed().as_secs_f64();
        assert!(
            after_switch >= before_seek - 0.15
                && after_switch <= before_seek + switch_elapsed + 0.15,
            "device switch did not preserve playback position: {before_seek} -> {after_switch}"
        );
        thread::sleep(Duration::from_millis(200));
        let output = worker.output.as_ref().expect("switched output stream");
        assert!(output.is_alive(), "switched output stream stopped");
        assert!(
            output._callback_ticks.load(Ordering::Acquire) > 0,
            "switched output callback did not run"
        );
        assert!(
            worker.current_position() > after_switch + 0.1,
            "playback did not advance after device switch"
        );

        let landed = worker.handle_seek(1.0).expect("seek playback");
        assert!((landed - 1.0).abs() < 0.1, "seek landed at {landed}");
        thread::sleep(Duration::from_millis(250));
        let after_seek = worker.current_position();
        assert!(
            after_seek > landed + 0.1,
            "decoder did not continue after seeking: {after_seek}"
        );

        worker.stop_active();
        worker.output = None;
        std::fs::remove_dir_all(dir).unwrap();
    }
}
