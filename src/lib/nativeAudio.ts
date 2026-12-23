import { invoke } from "@tauri-apps/api/core";
import type { EqualizerGains } from "./equalizer";
import { useSettingsStore } from "@/store/useSettingsStore";

export interface NativeAudioState {
  is_playing: boolean;
  position: number;
  duration: number;
  ended: boolean;
  path: string | null;
  error?: string | null;
  visualization?: AudioVisualizationLevels;
}

export interface AudioVisualizationLevels {
  bass: number;
  mid: number;
  treble: number;
  rms: number;
}

export interface TrackMetadataForRpc {
  title: string;
  artist: string;
  duration?: number;
  filePath?: string;
}

export interface AudioOutputDevice {
  id: string;
  name: string;
  is_default: boolean;
  is_available: boolean;
}

export interface AudioOutputState {
  devices: AudioOutputDevice[];
  selected_device_id: string | null;
  selected_device_name: string | null;
  active_device_name: string | null;
}

let outputPreferenceGeneration = 0;
let outputSelectionQueue: Promise<void> = Promise.resolve();
let outputDeviceRetryTimer: ReturnType<typeof setInterval> | null = null;
let outputRestoreInFlight = false;

function enqueueOutputDeviceSelection(deviceId: string | null): Promise<AudioOutputState> {
  const request = outputSelectionQueue.then(() =>
    invoke<AudioOutputState>("audio_set_output_device", { deviceId })
  );
  outputSelectionQueue = request.then(
    () => undefined,
    () => undefined
  );
  return request;
}

export async function listAudioOutputDevices(): Promise<AudioOutputState> {
  return invoke<AudioOutputState>("audio_list_output_devices");
}

export async function setAudioOutputDevice(
  deviceId: string | null
): Promise<AudioOutputState> {
  if (deviceId !== useSettingsStore.getState().audioOutputDeviceId) {
    outputPreferenceGeneration += 1;
    if (outputDeviceRetryTimer !== null) {
      clearInterval(outputDeviceRetryTimer);
      outputDeviceRetryTimer = null;
    }
  }
  return enqueueOutputDeviceSelection(deviceId);
}

async function restoreSavedAudioOutputDevice(
  rememberUnavailablePreference = false
): Promise<boolean> {
  const settings = useSettingsStore.getState();
  const savedId = settings.audioOutputDeviceId;
  if (!savedId) return true;

  const generation = outputPreferenceGeneration;
  let targetId = savedId;
  let matchedDevice: AudioOutputDevice | undefined;

  if (savedId !== "__default__") {
    try {
      const state = await listAudioOutputDevices();
      matchedDevice =
        state.devices.find((device) => device.id === savedId && device.is_available) ??
        state.devices.find(
          (device) =>
            device.name === settings.audioOutputDeviceName && device.is_available
        );
      if (matchedDevice) targetId = matchedDevice.id;
    } catch (error) {
      console.warn("Could not enumerate outputs while restoring the saved audio device:", error);
    }
  }

  if (generation !== outputPreferenceGeneration) return true;
  if (
    savedId !== "__default__" &&
    !matchedDevice &&
    !rememberUnavailablePreference
  ) {
    return false;
  }

  let state: AudioOutputState;
  try {
    state = await enqueueOutputDeviceSelection(targetId);
  } catch (error) {
    if (generation !== outputPreferenceGeneration) return true;
    if (savedId === "__default__") throw error;
    console.warn("Could not apply the saved audio output preference yet:", error);
    return false;
  }
  if (generation !== outputPreferenceGeneration) return true;
  if (!matchedDevice) return savedId === "__default__";

  useSettingsStore.getState().setAudioOutputDevice(
    state.selected_device_id ?? matchedDevice.id,
    state.selected_device_name ?? matchedDevice.name
  );
  return true;
}

function retrySavedAudioOutputDeviceUntilAvailable(): void {
  if (outputDeviceRetryTimer !== null) return;
  outputDeviceRetryTimer = setInterval(() => {
    if (outputRestoreInFlight) return;
    outputRestoreInFlight = true;
    void restoreSavedAudioOutputDevice()
      .then((restored) => {
        if (restored && outputDeviceRetryTimer !== null) {
          clearInterval(outputDeviceRetryTimer);
          outputDeviceRetryTimer = null;
        }
      })
      .catch((error) => {
        console.warn("Could not retry the saved audio output preference:", error);
      })
      .finally(() => {
        outputRestoreInFlight = false;
      });
  }, 5_000);
}

export async function setNativeEqualizer(
  enabled: boolean,
  gainsDb: EqualizerGains
): Promise<void> {
  return invoke<void>("audio_set_equalizer", { enabled, gainsDb });
}

type Listener = (ev?: any) => void;

interface BrowserVisualizationCapture {
  context: AudioContext;
  stream: MediaStream;
  source: MediaStreamAudioSourceNode;
  analyser: AnalyserNode;
  silentGain: GainNode;
  frequencyData: Float32Array<ArrayBuffer>;
  stopped: boolean;
}

const EMPTY_VISUALIZATION: AudioVisualizationLevels = {
  bass: 0,
  mid: 0,
  treble: 0,
  rms: 0,
};

function readBandRms(
  frequencyData: ArrayLike<number>,
  binWidth: number,
  lowHz: number,
  highHz: number
): number {
  const firstBin = Math.max(0, Math.floor(lowHz / binWidth));
  const lastBin = Math.min(
    frequencyData.length,
    Math.ceil(highHz / binWidth)
  );
  let power = 0;
  let count = 0;
  for (let bin = firstBin; bin < lastBin; bin += 1) {
    const decibels = frequencyData[bin];
    if (!Number.isFinite(decibels) || decibels <= -100) continue;
    const amplitude = 10 ** (decibels / 20);
    power += amplitude * amplitude;
    count += 1;
  }
  return count ? Math.min(1, Math.sqrt(power / count)) : 0;
}

export function decodeFileUrlToPath(src: string): string {
  try {
    const parsed = new URL(src);
    let decoded = decodeURIComponent(parsed.pathname);

    // Handle `file://server/share/file.mp3` (Windows UNC path)
    if (
      parsed.protocol === "file:" &&
      parsed.host &&
      parsed.host.toLowerCase() !== "localhost"
    ) {
      return `\\\\${parsed.host}${decoded.replace(/\//g, "\\")}`;
    }

    // Windows verbatim/UNC path inside asset URL (e.g., `/\\?\C:\...`)
    if (/^\/+\\\\/.test(decoded)) {
      return decoded.replace(/^\/+/, "");
    }

    // Windows drive letter with forward or backslash (`/C:/...` or `/C:\...`)
    if (/^\/+[a-zA-Z]:[\\/]/.test(decoded)) {
      return decoded.replace(/^\/+/, "");
    }

    // Collapse multiple leading slashes on Unix paths (`//home/...` -> `/home/...`)
    if (/^\/\/+/.test(decoded)) {
      decoded = decoded.replace(/^\/+/, "/");
    }

    return decoded;
  } catch {
    return src;
  }
}

class NativeAudioController {
  private _src = "";
  private _loadedPath = "";
  private _playGeneration = 0;
  private _currentTime = 0;
  private _duration = 0;
  private _volume = 1;
  private _muted = false;
  private _paused = true;
  private _ended = false;
  private _soughtAfterEnd = false;
  private _loop = false;
  private _playbackRate = 1;
  private _pollTimer: number | null = null;
  private _pollInFlight = false;
  private _seekVersion = 0;
  private _lastSeekAt = 0;
  private _seekInFlight = false;
  private _queuedSeek: number | null = null;
  private _listeners: Map<string, Set<Listener>> = new Map();
  private _inlineHandlers: Map<string, Listener | null> = new Map();
  private _fallbackAudio: HTMLAudioElement | null = null;
  private _visualizationEnabled = true;
  private _visualization: AudioVisualizationLevels = { ...EMPTY_VISUALIZATION };
  private _visualizationSync: Promise<void> = Promise.resolve();
  private _visualizationRefreshInFlight = false;
  private _browserVisualization: BrowserVisualizationCapture | null = null;
  private _equalizerSync: Promise<void> = Promise.resolve();
  private _outputDeviceSync: Promise<void> = Promise.resolve();
  private _meta: TrackMetadataForRpc = { title: "Aurora", artist: "" };

  constructor() {
    const settings = useSettingsStore.getState();
    this._equalizerSync = setNativeEqualizer(
      settings.equalizerEnabled,
      settings.equalizerGains
    ).catch((error) => {
      console.warn("Could not initialize native equalizer settings:", error);
    });
    this._visualizationEnabled = settings.visualizationEnabled;
    this._visualizationSync = this.syncVisualization(
      settings.visualizationEnabled
    ).catch((error) => {
      console.warn("Could not initialize audio visualization settings:", error);
    });
    this._outputDeviceSync = restoreSavedAudioOutputDevice(true)
      .then((restored) => {
        if (!restored) retrySavedAudioOutputDeviceUntilAvailable();
      })
      .catch((error) => {
        console.warn("Could not restore the saved audio output device:", error);
        retrySavedAudioOutputDeviceUntilAvailable();
      });
  }

  public autoplay = false;
  public controls = false;
  public defaultMuted = false;
  public defaultPlaybackRate = 1;
  public preload = "auto";
  public crossOrigin: string | null = null;
  public error: MediaError | null = null;

  public get readyState(): number {
    return this._src ? 4 : 0;
  }

  public get networkState(): number {
    return this._src ? 1 : 0;
  }

  public get seeking(): boolean {
    return this._seekInFlight;
  }

  public get ended(): boolean {
    return this._ended;
  }

  public get currentSrc(): string {
    return this._src;
  }

  public get loop(): boolean {
    return this._loop;
  }

  public set loop(val: boolean) {
    this._loop = Boolean(val);
    if (this._fallbackAudio) this._fallbackAudio.loop = this._loop;
  }

  public get playbackRate(): number {
    return this._playbackRate;
  }

  public set playbackRate(val: number) {
    this._playbackRate = Number.isFinite(val) && val > 0 ? val : 1;
    if (this._fallbackAudio) this._fallbackAudio.playbackRate = this._playbackRate;
  }

  public get buffered() {
    const dur = this._duration || 0;
    return {
      length: dur > 0 ? 1 : 0,
      start: (_i: number) => 0,
      end: (_i: number) => dur,
    };
  }

  public get seekable() {
    const dur = this._duration || 0;
    return {
      length: dur > 0 ? 1 : 0,
      start: (_i: number) => 0,
      end: (_i: number) => dur,
    };
  }

  public get played() {
    const cur = this._currentTime || 0;
    return {
      length: cur > 0 ? 1 : 0,
      start: (_i: number) => 0,
      end: (_i: number) => cur,
    };
  }

  private setInlineHandler(event: string, fn: Listener | null) {
    const prev = this._inlineHandlers.get(event);
    if (prev) this.removeEventListener(event, prev);
    this._inlineHandlers.set(event, fn);
    if (fn) this.addEventListener(event, fn);
  }

  public get onplay() { return this._inlineHandlers.get("play") ?? null; }
  public set onplay(fn: Listener | null) { this.setInlineHandler("play", fn); }

  public get onpause() { return this._inlineHandlers.get("pause") ?? null; }
  public set onpause(fn: Listener | null) { this.setInlineHandler("pause", fn); }

  public get onended() { return this._inlineHandlers.get("ended") ?? null; }
  public set onended(fn: Listener | null) { this.setInlineHandler("ended", fn); }

  public get ontimeupdate() { return this._inlineHandlers.get("timeupdate") ?? null; }
  public set ontimeupdate(fn: Listener | null) { this.setInlineHandler("timeupdate", fn); }

  public get onloadedmetadata() { return this._inlineHandlers.get("loadedmetadata") ?? null; }
  public set onloadedmetadata(fn: Listener | null) { this.setInlineHandler("loadedmetadata", fn); }

  public get onloadeddata() { return this._inlineHandlers.get("loadeddata") ?? null; }
  public set onloadeddata(fn: Listener | null) { this.setInlineHandler("loadeddata", fn); }

  public get oncanplay() { return this._inlineHandlers.get("canplay") ?? null; }
  public set oncanplay(fn: Listener | null) { this.setInlineHandler("canplay", fn); }

  public get oncanplaythrough() { return this._inlineHandlers.get("canplaythrough") ?? null; }
  public set oncanplaythrough(fn: Listener | null) { this.setInlineHandler("canplaythrough", fn); }

  public get onwaiting() { return this._inlineHandlers.get("waiting") ?? null; }
  public set onwaiting(fn: Listener | null) { this.setInlineHandler("waiting", fn); }

  public get onplaying() { return this._inlineHandlers.get("playing") ?? null; }
  public set onplaying(fn: Listener | null) { this.setInlineHandler("playing", fn); }

  public get onseeking() { return this._inlineHandlers.get("seeking") ?? null; }
  public set onseeking(fn: Listener | null) { this.setInlineHandler("seeking", fn); }

  public get onseeked() { return this._inlineHandlers.get("seeked") ?? null; }
  public set onseeked(fn: Listener | null) { this.setInlineHandler("seeked", fn); }

  public get onvolumechange() { return this._inlineHandlers.get("volumechange") ?? null; }
  public set onvolumechange(fn: Listener | null) { this.setInlineHandler("volumechange", fn); }

  public get ondurationchange() { return this._inlineHandlers.get("durationchange") ?? null; }
  public set ondurationchange(fn: Listener | null) { this.setInlineHandler("durationchange", fn); }

  public get onerror() { return this._inlineHandlers.get("error") ?? null; }
  public set onerror(fn: Listener | null) { this.setInlineHandler("error", fn); }

  public canPlayType(_type: string): CanPlayTypeResult {
    return "probably";
  }

  public fastSeek(time: number): void {
    this.currentTime = time;
  }

  public setAttribute(name: string, value: string): void {
    if (name === "src") {
      this.src = value;
    }
  }

  public removeAttribute(name: string): void {
    if (name === "src") {
      this.src = "";
    }
  }

  public getAttribute(name: string): string | null {
    if (name === "src") {
      return this._src || null;
    }
    return null;
  }

  public setTrackMetadata(meta: TrackMetadataForRpc) {
    this._meta = meta;
    if (meta.duration && meta.duration > 0 && this._duration <= 0) {
      this._duration = meta.duration;
    }
  }

  public syncEqualizer(enabled: boolean, gainsDb: EqualizerGains): Promise<void> {
    this._equalizerSync = setNativeEqualizer(enabled, gainsDb);
    return this._equalizerSync;
  }

  public syncNormalization(enabled: boolean): Promise<void> {
    return invoke<void>('audio_set_normalization_enabled', { enabled });
  }

  public syncVisualization(enabled: boolean): Promise<void> {
    this._visualizationEnabled = enabled;
    if (!enabled) this.resetVisualization();
    this._visualizationSync = invoke<void>(
      "audio_set_visualization_enabled",
      { enabled }
    );
    return this._visualizationSync;
  }

  public readVisualization(target: AudioVisualizationLevels): void {
    if (!this._visualizationEnabled || this._paused) {
      Object.assign(target, EMPTY_VISUALIZATION);
      return;
    }

    const browser = this._browserVisualization;
    if (browser) {
      browser.analyser.getFloatFrequencyData(browser.frequencyData);
      const binWidth = browser.context.sampleRate / browser.analyser.fftSize;
      target.bass = readBandRms(browser.frequencyData, binWidth, 30, 250);
      target.mid = readBandRms(browser.frequencyData, binWidth, 250, 4_000);
      target.treble = readBandRms(browser.frequencyData, binWidth, 4_000, 16_000);
      target.rms = Math.max(target.bass, target.mid, target.treble);
      return;
    }

    target.bass = this._visualization.bass;
    target.mid = this._visualization.mid;
    target.treble = this._visualization.treble;
    target.rms = this._visualization.rms;
  }

  /**
   * Pulls a fresh native-analysis frame without touching playback position or
   * emitting React/store updates. Used by the fullscreen visualizer at a higher
   * cadence than the 5 Hz playback-status poll.
   */
  public async refreshVisualization(): Promise<void> {
    if (
      !this._visualizationEnabled ||
      this._paused ||
      this._browserVisualization ||
      this._visualizationRefreshInFlight
    ) {
      return;
    }
    this._visualizationRefreshInFlight = true;
    try {
      const levels = await invoke<AudioVisualizationLevels>(
        "audio_get_visualization"
      );
      if (this._visualizationEnabled && !this._paused) {
        this._visualization = levels ?? { ...EMPTY_VISUALIZATION };
      }
    } catch {
    } finally {
      this._visualizationRefreshInFlight = false;
    }
  }

  public startVisualizationCapture(): {
    supported: boolean;
    stop: () => void;
  } {
    const noop = () => {};
    if (!this.isWebAudioUrl(this._src) || !this._fallbackAudio) {
      return { supported: true, stop: noop };
    }
    if (!this._visualizationEnabled) {
      return { supported: false, stop: noop };
    }

    const audio = this._fallbackAudio as HTMLAudioElement & {
      captureStream?: () => MediaStream;
      webkitCaptureStream?: () => MediaStream;
    };
    let stream: MediaStream | null = null;
    let context: AudioContext | null = null;
    try {
      stream = audio.captureStream?.() ?? audio.webkitCaptureStream?.() ?? null;
      if (!stream?.getAudioTracks().length || typeof window.AudioContext === 'undefined') {
        stream?.getTracks().forEach((track) => track.stop());
        return { supported: false, stop: noop };
      }

      context = new window.AudioContext();
      const source = context.createMediaStreamSource(stream);
      const analyser = context.createAnalyser();
      const silentGain = context.createGain();
      analyser.fftSize = 1024;
      analyser.smoothingTimeConstant = 0.7;
      silentGain.gain.value = 0;
      source.connect(analyser);
      analyser.connect(silentGain);
      silentGain.connect(context.destination);
      const capture: BrowserVisualizationCapture = {
        context,
        stream,
        source,
        analyser,
        silentGain,
        frequencyData: new Float32Array(analyser.frequencyBinCount),
        stopped: false,
      };
      this._browserVisualization = capture;
      void context.resume().catch(() => {});
      return {
        supported: true,
        stop: () => this.stopVisualizationCapture(capture),
      };
    } catch {
      stream?.getTracks().forEach((track) => track.stop());
      if (context && context.state !== 'closed') {
        void context.close().catch(() => {});
      }
      return { supported: false, stop: noop };
    }
  }

  private stopVisualizationCapture(capture: BrowserVisualizationCapture): void {
    if (capture.stopped) return;
    capture.stopped = true;
    if (this._browserVisualization === capture) {
      this._browserVisualization = null;
    }
    capture.source.disconnect();
    capture.analyser.disconnect();
    capture.silentGain.disconnect();
    capture.stream.getTracks().forEach((track) => track.stop());
    if (capture.context.state !== 'closed') {
      void capture.context.close().catch(() => {});
    }
  }

  private resetVisualization(): void {
    this._visualization = { ...EMPTY_VISUALIZATION };
  }

  private setNativeError(err: unknown, code = 4): Error {
    const message =
      err instanceof Error
        ? err.message
        : typeof err === "string"
          ? err
          : "Audio playback failed";
    this.error = { code, message } as MediaError;
    this.emit("error");
    return err instanceof Error ? err : new Error(message);
  }

  private isWebAudioUrl(src: string): boolean {
    return /^https?:\/\/(?!asset\.localhost)/i.test(src) || /^blob:/i.test(src) || /^data:/i.test(src);
  }

  private isAssetUrl(src: string): boolean {
    return (
      /^https?:\/\/asset\.localhost\//i.test(src) ||
      /^asset:\/\/localhost\//i.test(src) ||
      /^file:\/\//i.test(src)
    );
  }

  private async resolveNativePath(src: string): Promise<string> {
    if (this.isAssetUrl(src)) {
      if (this._meta.filePath && this._meta.filePath.trim()) {
        return this._meta.filePath.trim();
      }
      return decodeFileUrlToPath(src);
    }
    if (src.startsWith("/api/media/")) {
      try {
        const resolved = await invoke<{ url: string; filePath: string | null }>(
          "resolve_media_url",
          { url: src }
        );
        if (resolved?.filePath) return resolved.filePath;
      } catch {}
    }
    if (this._meta.filePath && this._meta.filePath.trim() && src === this._meta.filePath) {
      return this._meta.filePath.trim();
    }
    return src;
  }

  public get src(): string {
    return this._src;
  }

  public set src(value: string) {
    const next = value || "";
    if (this._src === next) return;

    this._playGeneration += 1;
    this.stopPolling();
    if (this._browserVisualization) {
      this.stopVisualizationCapture(this._browserVisualization);
    }

    this._src = next;
    this._loadedPath = "";
    this._currentTime = 0;
    this._ended = false;
    this._soughtAfterEnd = false;
    this._paused = true;
    this.resetVisualization();
    this._queuedSeek = null;
    this.error = null;
    this._duration = this._meta.duration || 0;

    if (!next) {
      invoke("audio_stop").catch(() => {});
      if (this._fallbackAudio) {
        this._fallbackAudio.pause();
        this._fallbackAudio.removeAttribute("src");
        this._fallbackAudio.load();
      }
      return;
    }

    if (this.isWebAudioUrl(next)) {
      invoke("audio_stop").catch(() => {});
      if (!this._fallbackAudio) {
        this._fallbackAudio = new Audio();
        this._fallbackAudio.addEventListener("timeupdate", () => {
          this._currentTime = this._fallbackAudio?.currentTime || 0;
          if (this._fallbackAudio?.duration && Number.isFinite(this._fallbackAudio.duration)) {
            this._duration = this._fallbackAudio.duration;
          }
          this.emit("timeupdate");
        });
        this._fallbackAudio.addEventListener("loadedmetadata", () => {
          if (this._fallbackAudio?.duration && Number.isFinite(this._fallbackAudio.duration)) {
            this._duration = this._fallbackAudio.duration;
          }
          this.emit("loadedmetadata");
          this.emit("canplay");
        });
        this._fallbackAudio.addEventListener("ended", () => {
          this._paused = true;
          this._ended = true;
          this.emit("ended");
        });
        this._fallbackAudio.addEventListener("error", () => {
          this.error = this._fallbackAudio?.error ?? null;
          this.emit("error");
        });
      }
      this._fallbackAudio.src = next;
      this._fallbackAudio.loop = this._loop;
      this._fallbackAudio.muted = this._muted;
      this._fallbackAudio.volume = this._volume;
      this._fallbackAudio.load();
    } else {
      if (this._fallbackAudio) {
        this._fallbackAudio.pause();
        this._fallbackAudio.removeAttribute("src");
      }
      invoke("audio_stop").catch(() => {});
      queueMicrotask(() => {
        if (this._src === next) {
          this.emit("loadedmetadata");
          this.emit("canplay");
        }
      });
    }
  }

  public get currentTime(): number {
    return this._currentTime;
  }

  public set currentTime(val: number) {
    const target = Math.max(0, Number.isFinite(val) ? val : 0);
    this._currentTime = target;
    if (this._ended) {
      this._soughtAfterEnd = true;
    }
    this._ended = false;
    this._seekVersion += 1;
    this._lastSeekAt = performance.now();
    this.emit("seeking");

    if (this.isWebAudioUrl(this._src) && this._fallbackAudio) {
      this._fallbackAudio.currentTime = target;
      this.emit("seeked");
      this.emit("timeupdate");
      return;
    }

    if (this._src && this._loadedPath) {
      this.dispatchNativeSeek(target, this._seekVersion);
    }

    this.emit("seeked");
    this.emit("timeupdate");
  }

  private dispatchNativeSeek(target: number, version: number): void {
    if (this._seekInFlight) {
      this._queuedSeek = target;
      return;
    }
    this._seekInFlight = true;
    const expectedSrc = this._src;

    invoke<number>("audio_seek", { positionSecs: target })
      .then((landed) => {
        if (this._src === expectedSrc && version === this._seekVersion && Number.isFinite(landed)) {
          this._currentTime = landed;
          this._lastSeekAt = performance.now();
          this.emit("timeupdate");
        }
      })
      .catch((err) => {
        if (this._src === expectedSrc) {
          this.setNativeError(err, 3);
        }
      })
      .finally(() => {
        this._seekInFlight = false;
        const queued = this._queuedSeek;
        this._queuedSeek = null;
        if (queued !== null && this._src === expectedSrc && this._loadedPath) {
          this.dispatchNativeSeek(queued, this._seekVersion);
        }
      });
  }

  public get duration(): number {
    return this._duration;
  }

  public get paused(): boolean {
    return this._paused;
  }

  public get volume(): number {
    return this._volume;
  }

  public set volume(val: number) {
    this._volume = Math.max(0, Math.min(1, val));
    const effective = this._muted ? 0 : this._volume;
    if (this.isWebAudioUrl(this._src) && this._fallbackAudio) {
      this._fallbackAudio.volume = effective;
    } else {
      invoke("audio_set_volume", { volume: effective }).catch(() => {});
    }
    this.emit("volumechange");
  }

  public get muted(): boolean {
    return this._muted;
  }

  public set muted(val: boolean) {
    this._muted = Boolean(val);
    const effective = this._muted ? 0 : this._volume;
    if (this.isWebAudioUrl(this._src) && this._fallbackAudio) {
      this._fallbackAudio.muted = this._muted;
    } else {
      invoke("audio_set_volume", { volume: effective }).catch(() => {});
    }
    this.emit("volumechange");
  }

  public async play(): Promise<void> {
    if (!this._src) return;
    const gen = ++this._playGeneration;
    const targetSrc = this._src;
    this.error = null;

    if (this.isWebAudioUrl(targetSrc) && this._fallbackAudio) {
      this._fallbackAudio.muted = this._muted;
      this._fallbackAudio.volume = this._volume;
      await this._fallbackAudio.play();
      if (gen !== this._playGeneration) return;
      this._paused = false;
      this._ended = false;
      this.emit("play");
      this.emit("playing");
      return;
    }

    const path = await this.resolveNativePath(targetSrc);
    if (gen !== this._playGeneration) return;
    try {
      await Promise.all([this._equalizerSync, this._outputDeviceSync]);
    } catch (err) {
      if (gen !== this._playGeneration) return;
      throw this.setNativeError(err, 4);
    }
    if (gen !== this._playGeneration) return;

    if (this._loadedPath === path && !this._ended) {
      try {
        await invoke("audio_resume");
        if (gen !== this._playGeneration) return;
        this._paused = false;
        this.startPolling();
        this.emit("play");
        this.emit("playing");
        return;
      } catch {
        // If resume failed (e.g. backend dropped stream), fall through to full audio_play
        this._loadedPath = "";
      }
    }

    const seekOffset =
      this._ended && !this._soughtAfterEnd ? 0 : this._currentTime;
    this._soughtAfterEnd = false;

    let dur: number;
    try {
      dur = await invoke<number>("audio_play", {
        path,
        volume: this._muted ? 0 : this._volume,
        durationHint: this._meta.duration || null,
      });
    } catch (err) {
      if (gen !== this._playGeneration) return;
      throw this.setNativeError(err, 4);
    }

    if (gen !== this._playGeneration) {
      if (this._src !== targetSrc || !this._src) {
        invoke("audio_stop").catch(() => {});
      } else {
        this._loadedPath = path;
        invoke("audio_pause").catch(() => {});
      }
      return;
    }

    this._loadedPath = path;
    if (dur && Number.isFinite(dur) && dur > 0) {
      this._duration = dur;
    }

    this._paused = false;
    this._ended = false;

    if (seekOffset > 0.1) {
      this._currentTime = seekOffset;
      this._lastSeekAt = performance.now();
      try {
        const landed = await invoke<number>("audio_seek", { positionSecs: seekOffset });
        if (gen === this._playGeneration && Number.isFinite(landed)) {
          this._currentTime = landed;
        }
      } catch (err) {
        if (gen === this._playGeneration) {
          this.setNativeError(err, 3);
        }
      }
    } else {
      this._currentTime = 0;
    }

    if (gen !== this._playGeneration) return;

    this.emit("loadedmetadata");
    this.emit("loadeddata");
    this.emit("durationchange");
    this.emit("canplay");
    this.emit("canplaythrough");
    this.emit("play");
    this.emit("playing");
    this.startPolling();
  }

  public pause(): void {
    this._playGeneration += 1;
    if (this.isWebAudioUrl(this._src) && this._fallbackAudio) {
      this._fallbackAudio.pause();
    } else {
      invoke("audio_pause").catch(() => {});
    }
    this._paused = true;
    this.resetVisualization();
    this.stopPolling();
    this.emit("pause");
  }

  public load(): void {}

  public addEventListener(event: string, listener: Listener): void {
    if (!this._listeners.has(event)) {
      this._listeners.set(event, new Set());
    }
    this._listeners.get(event)!.add(listener);
  }

  public removeEventListener(event: string, listener: Listener): void {
    this._listeners.get(event)?.delete(listener);
  }

  public dispatchEvent(_event: Event): boolean {
    return true;
  }

  private emit(event: string): void {
    const ev = { type: event, target: this, currentTarget: this };
    this._listeners.get(event)?.forEach((fn) => {
      try {
        fn(ev);
      } catch (e) {
        console.error("[NativeAudio] Listener error:", e);
      }
    });
  }

  private startPolling(): void {
    this.stopPolling();
    this._pollTimer = window.setInterval(async () => {
      if (this._pollInFlight || this._paused) return;
      this._pollInFlight = true;
      const pollGen = this._playGeneration;
      const pollSeekVer = this._seekVersion;
      try {
        const st = await invoke<NativeAudioState>("audio_get_state");
        if (this._paused || pollGen !== this._playGeneration) return;

        if (st.error) {
          this._paused = true;
          this.stopPolling();
          this.setNativeError(st.error, 4);
          return;
        }
        this._visualization = st.visualization ?? { ...EMPTY_VISUALIZATION };

        const recentlySought =
          this._seekInFlight ||
          pollSeekVer !== this._seekVersion ||
          performance.now() - this._lastSeekAt < 250;

        if (!recentlySought && Number.isFinite(st.position) && st.position >= 0) {
          this._currentTime = st.position;
        }
        if (st.duration > 0 && Math.abs(st.duration - this._duration) > 0.05) {
          this._duration = st.duration;
          this.emit("durationchange");
        }
        this.emit("timeupdate");

        if (st.ended) {
          if (this._loop) {
            this._currentTime = 0;
            this._ended = true;
            this._soughtAfterEnd = false;
            await this.play();
            return;
          }
          this._paused = true;
          this._ended = true;
          this._soughtAfterEnd = false;
          this._loadedPath = "";
          this.resetVisualization();
          this.stopPolling();
          this.emit("ended");
        }
      } catch {
      } finally {
        this._pollInFlight = false;
      }
    }, 200);
  }

  private stopPolling(): void {
    if (this._pollTimer !== null) {
      clearInterval(this._pollTimer);
      this._pollTimer = null;
    }
    this._pollInFlight = false;
  }
}

export const nativeAudio = new NativeAudioController();
