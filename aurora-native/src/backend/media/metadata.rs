use std::fs::File;
use std::path::Path;

use lofty::file::AudioFile;
use lofty::probe::read_from_path;
use serde::Serialize;
use symphonia::core::codecs::{
    CODEC_TYPE_AAC, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC, CODEC_TYPE_MP3, CODEC_TYPE_OPUS,
    CODEC_TYPE_PCM_F32LE, CODEC_TYPE_PCM_S16LE, CODEC_TYPE_PCM_S24LE, CODEC_TYPE_PCM_S32LE,
    CODEC_TYPE_VORBIS,
};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioQualityInfo {
    pub container: String,
    pub codec: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u32>,
    pub channels: Option<u8>,
    pub duration_seconds: u64,
    pub file_size_bytes: u64,
    pub lossless_codec: Option<bool>,
    pub notes: Vec<String>,
}

fn codec_description(codec: symphonia::core::codecs::CodecType) -> (&'static str, Option<bool>) {
    match codec {
        CODEC_TYPE_MP3 => ("MP3", Some(false)),
        CODEC_TYPE_AAC => ("AAC", Some(false)),
        CODEC_TYPE_VORBIS => ("Vorbis", Some(false)),
        CODEC_TYPE_OPUS => ("Opus", Some(false)),
        CODEC_TYPE_FLAC => ("FLAC", Some(true)),
        CODEC_TYPE_ALAC => ("Apple Lossless (ALAC)", Some(true)),
        CODEC_TYPE_PCM_S16LE | CODEC_TYPE_PCM_S24LE | CODEC_TYPE_PCM_S32LE
        | CODEC_TYPE_PCM_F32LE => ("PCM", Some(true)),
        _ => ("Unknown", None),
    }
}

fn container_description(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("aac") => "ADTS AAC",
        Some("flac") => "FLAC stream",
        Some("m4a" | "mp4" | "m4b") => "ISO Base Media File Format",
        Some("mp3") => "MPEG audio stream",
        Some("oga" | "ogg" | "opus") => "Ogg",
        Some("wav") => "RIFF/WAVE",
        _ => "Unknown container",
    }
}

/// Reads technical properties without decoding the full audio stream.
pub fn inspect_audio_file(path: &Path) -> Result<AudioQualityInfo, String> {
    let file_size_bytes = std::fs::metadata(path)
        .map_err(|error| format!("Could not read file metadata: {error}"))?
        .len();
    let tagged = read_from_path(path)
        .map_err(|error| format!("Could not inspect audio metadata: {error}"))?;

    let file = File::open(path).map_err(|error| format!("Could not open audio file: {error}"))?;
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            MediaSourceStream::new(Box::new(file), Default::default()),
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(|error| format!("Could not identify audio codec: {error}"))?;
    let container = container_description(path);
    let format = probed.format;
    let track = format
        .default_track()
        .or_else(|| format.tracks().first())
        .ok_or_else(|| "No audio stream was found in the file.".to_string())?;
    let (codec, lossless_codec) = codec_description(track.codec_params.codec);
    let properties = tagged.properties();

    let mut notes = Vec::new();
    match lossless_codec {
        Some(true) => notes.push(
            "The detected codec is lossless; this cannot establish that the original source was lossless."
                .to_string(),
        ),
        Some(false) => notes.push(
            "A high bitrate does not establish that the lossy source was high quality."
                .to_string(),
        ),
        None => notes.push(
            "The codec could not be classified reliably; no source-quality claim is made."
                .to_string(),
        ),
    }

    Ok(AudioQualityInfo {
        container: container.to_string(),
        codec: codec.to_string(),
        bitrate_kbps: properties.overall_bitrate(),
        sample_rate_hz: track.codec_params.sample_rate,
        bit_depth: track.codec_params.bits_per_sample,
        channels: track
            .codec_params
            .channels
            .map(|channels| channels.count() as u8),
        duration_seconds: properties.duration().as_secs(),
        file_size_bytes,
        lossless_codec,
        notes,
    })
}

/// Reads the duration in seconds from a local audio file. Returns 0 when the
/// format is unsupported or metadata is missing.
pub fn read_duration_seconds(path: &Path) -> u64 {
    let Ok(tagged) = read_from_path(path) else {
        return 0;
    };
    let duration = tagged.properties().duration();
    duration.as_secs()
}

#[cfg(test)]
mod tests {
    use super::inspect_audio_file;
    use std::io::Write;
    use std::path::Path;

    fn write_test_wav(path: &Path) {
        let sample_rate = 44_100u32;
        let channels = 2u16;
        let bits_per_sample = 16u16;
        let data_size = sample_rate * u32::from(channels) * u32::from(bits_per_sample / 8);
        let mut file = std::fs::File::create(path).expect("create wav");
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        file.write_all(&4u16.to_le_bytes()).unwrap();
        file.write_all(&bits_per_sample.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_size.to_le_bytes()).unwrap();
        file.write_all(&vec![0u8; data_size as usize]).unwrap();
    }

    #[test]
    fn inspects_codec_container_and_audio_properties() {
        let root =
            std::env::temp_dir().join(format!("aurora-quality-inspector-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("create temp directory");
        let path = root.join("test.wav");
        write_test_wav(&path);

        let info = inspect_audio_file(&path).expect("inspect generated wav");
        assert_eq!(info.container, "RIFF/WAVE");
        assert_eq!(info.codec, "PCM");
        assert_eq!(info.sample_rate_hz, Some(44_100));
        assert_eq!(info.bit_depth, Some(16));
        assert_eq!(info.channels, Some(2));
        assert_eq!(info.duration_seconds, 1);
        assert_eq!(info.lossless_codec, Some(true));
        assert!(info.file_size_bytes > 44);

        std::fs::remove_dir_all(root).unwrap();
    }
}
