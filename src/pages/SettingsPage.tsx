// AURORA_PATCH: Settings page v5 - native IPC diagnostics, migration and media tools
'use client';

import { useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { usePlayerStore } from '@/store/usePlayerStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useAuthStore } from '@/store/useAuthStore';
import { syncNow } from '@/lib/librarySync';
// AURORA_FIX_SETTINGS_PAGE_V1
import {
  apiAudioIntegrationStatus,
  apiInstallYtDlp,
  apiRestoreDefaultMusicPlayer,
  apiSetDefaultMusicPlayer,
  apiYtDlpStatus,
  type AudioIntegrationStatus,
  type YtDlpStatus,
} from '@/lib/api';
import { themeById } from '@/lib/themes';
import { UiModeSelector } from '@/components/UiModeSelector';
import { AuroraLogo } from '@/components/AuroraLogo';
import { useDependencyInstallerStore } from '@/store/useDependencyInstallerStore';
import { Button } from '@/components/ui/Button';
import {
  checkBridgeStatus,
  probeDiscordConnection,
  type BridgeStatus,
} from '@/lib/discordClient';
import {
  DEFAULT_DISCORD_APP_ID,
  isValidDiscordAppId,
} from '@/lib/discordConfig';
import {
  listAudioOutputDevices,
  setAudioOutputDevice,
  type AudioOutputDevice,
  type AudioOutputState,
} from '@/lib/nativeAudio';

export default function SettingsPage() {
  const clearLibrary = usePlayerStore((s) => s.clearLibrary);

  const user = useAuthStore((s) => s.user);
  const syncing = useAuthStore((s) => s.syncing);
  const lastSyncAt = useAuthStore((s) => s.lastSyncAt);
  const syncError = useAuthStore((s) => s.syncError);

  const discordEnabled = useSettingsStore((s) => s.discordEnabled);
  const discordMode = useSettingsStore((s) => s.discordMode);
  const discordCustomAppId = useSettingsStore((s) => s.discordCustomAppId);
  const discordAppId = useSettingsStore((s) => s.discordAppId);
  const theme = useSettingsStore((s) => s.theme);
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';
  const setDiscordEnabled = useSettingsStore((s) => s.setDiscordEnabled);
  const setDiscordMode = useSettingsStore((s) => s.setDiscordMode);
  const setDiscordCustomAppId = useSettingsStore((s) => s.setDiscordCustomAppId);
  const reset = useSettingsStore((s) => s.reset);
  const titleBarMode = useSettingsStore((s) => s.titleBarMode);
  const setTitleBarMode = useSettingsStore((s) => s.setTitleBarMode);
  const visualizationEnabled = useSettingsStore((s) => s.visualizationEnabled);
  const setVisualizationEnabled = useSettingsStore(
    (s) => s.setVisualizationEnabled
  );
  const volumeNormalizationEnabled = useSettingsStore(
    (s) => s.volumeNormalizationEnabled
  );
  const setVolumeNormalizationEnabled = useSettingsStore(
    (s) => s.setVolumeNormalizationEnabled
  );
  const lyricsDisplayMode = useSettingsStore((s) => s.lyricsDisplayMode);
  const setLyricsDisplayMode = useSettingsStore((s) => s.setLyricsDisplayMode);
  const setOnboardingOpen = useSettingsStore((s) => s.setOnboardingOpen);
  const openDependencyInstaller = useDependencyInstallerStore((s) => s.openInstaller);

  const [appIdDraft, setAppIdDraft] = useState(discordCustomAppId);
  const [appIdError, setAppIdError] = useState<string | null>(null);
  const [savedFlash, setSavedFlash] = useState(false);
  const savedFlashTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [bridgeStatus, setBridgeStatus] = useState<BridgeStatus | null>(null);
  const [checkingBridge, setCheckingBridge] = useState(true);
  const [syncingNow, setSyncingNow] = useState(false);
  const [ytdlpBusy, setYtdlpBusy] = useState(false);
  const [ytdlpStatus, setYtdlpStatus] = useState<YtDlpStatus | null>(null);
  const [integration, setIntegration] = useState<AudioIntegrationStatus | null>(null);
  const [integrationBusy, setIntegrationBusy] = useState(false);
  const [integrationMessage, setIntegrationMessage] = useState<string | null>(null);
  const [audioOutput, setAudioOutput] = useState<AudioOutputState | null>(null);
  const [audioOutputBusy, setAudioOutputBusy] = useState(false);
  const [audioOutputMessage, setAudioOutputMessage] = useState<string | null>(null);
  const persistedAudioOutputId = useSettingsStore((s) => s.audioOutputDeviceId);
  const persistedAudioOutputName = useSettingsStore((s) => s.audioOutputDeviceName);
  const setPersistedAudioOutput = useSettingsStore((s) => s.setAudioOutputDevice);

  const activeTheme = themeById(theme);

  useEffect(
    () => () => {
      if (savedFlashTimer.current) clearTimeout(savedFlashTimer.current);
    },
    []
  );

  const refreshAudioOutput = async () => {
    setAudioOutputBusy(true);
    setAudioOutputMessage(null);
    try {
      let state = await listAudioOutputDevices();
      if (
        state.selected_device_id == null &&
        persistedAudioOutputId
      ) {
        state = await setAudioOutputDevice(persistedAudioOutputId);
      }
      setAudioOutput(state);
      if (state.selected_device_name) {
        setPersistedAudioOutput(
          state.selected_device_id,
          state.selected_device_name
        );
      }
    } catch (error) {
      setAudioOutput(null);
      setAudioOutputMessage(
        error instanceof Error ? error.message : String(error)
      );
    } finally {
      setAudioOutputBusy(false);
    }
  };

  const refreshBridgeStatus = async () => {
    setCheckingBridge(true);
    const status = await probeDiscordConnection(
      discordAppId || DEFAULT_DISCORD_APP_ID
    );
    setBridgeStatus(status);
    setCheckingBridge(false);
  };

  useEffect(() => {
    let cancelled = false;

    checkBridgeStatus().then((status) => {
      if (cancelled) return;
      setBridgeStatus(status);
      setCheckingBridge(false);
    });
    apiAudioIntegrationStatus()
      .then((status) => {
        if (!cancelled) setIntegration(status);
      })
      .catch(() => {
        if (!cancelled) setIntegration(null);
      });
    refreshAudioOutput();

    return () => {
      cancelled = true;
    };
  }, []);

  const handleSaveAppId = () => {
    const trimmed = appIdDraft.trim();

    if (trimmed && !isValidDiscordAppId(trimmed)) {
      setAppIdError('The Discord Application ID must be 17 to 20 digits.');
      return;
    }

    setAppIdError(null);
    setDiscordCustomAppId(trimmed || DEFAULT_DISCORD_APP_ID);
    setDiscordMode('custom');
    setSavedFlash(true);
    if (savedFlashTimer.current) clearTimeout(savedFlashTimer.current);
    savedFlashTimer.current = setTimeout(() => {
      savedFlashTimer.current = null;
      setSavedFlash(false);
    }, 1400);
  };

  const handleSelectAudioOutput = async (device: AudioOutputDevice | null) => {
    setAudioOutputBusy(true);
    setAudioOutputMessage(null);
    try {
      const state = await setAudioOutputDevice(device?.id ?? "__default__");
      setAudioOutput(state);
      setPersistedAudioOutput(
        state.selected_device_id,
        state.selected_device_name ?? device?.name ?? null
      );
    } catch (error) {
      setAudioOutputMessage(
        error instanceof Error
          ? error.message
          : String(error)
      );
      await refreshAudioOutput();
    } finally {
      setAudioOutputBusy(false);
    }
  };

  const handleClearLibrary = () => {
    if (
      confirm(
        user
          ? 'WARNING: This removes all tracks and playlists from this device AND your synced account. Continue?'
          : 'WARNING: This will remove all local tracks and playlists from storage. Continue?'
      )
    ) {
      clearLibrary();
    }
  };

  const handleSyncNow = async () => {
    setSyncingNow(true);
    await syncNow();
    setSyncingNow(false);
  };

  const handleSetDefaultPlayer = async () => {
    setIntegrationBusy(true);
    setIntegrationMessage(null);
    try {
      const status = await apiSetDefaultMusicPlayer();
      setIntegration(status);
      const handler = status.defaults.find((item) => item.mime === 'audio/mpeg');
      setIntegrationMessage(
        handler?.desktopFile === 'auroramp.desktop'
          ? 'AuroraMP is now the default handler for supported audio files.'
          : `xdg-mime reports: ${handler?.desktopFile ?? 'no handler'}.`
      );
    } catch (error) {
      setIntegrationMessage(
        error instanceof Error ? error.message : 'Could not update the default player.'
      );
    } finally {
      setIntegrationBusy(false);
    }
  };

  const handleRestoreDefaultPlayer = async () => {
    setIntegrationBusy(true);
    setIntegrationMessage(null);
    try {
      const status = await apiRestoreDefaultMusicPlayer();
      setIntegration(status);
      setIntegrationMessage('Restored previous system audio associations.');
    } catch (error) {
      setIntegrationMessage(
        error instanceof Error ? error.message : 'Could not restore previous audio associations.'
      );
    } finally {
      setIntegrationBusy(false);
    }
  };

  const handleCheckYtDlp = async () => {
    setYtdlpBusy(true);
    try {
      setYtdlpStatus(await apiYtDlpStatus());
    } catch (error) {
      setYtdlpStatus({
        available: false,
        source: null,
        version: null,
        error:
          error instanceof Error ? error.message : 'yt-dlp check failed.',
        path: null,
        ffmpegAvailable: false,
        ffmpegSource: null,
        ffmpegVersion: null,
        ffmpegPath: null,
      });
    } finally {
      setYtdlpBusy(false);
    }
  };

  const handleInstallYtDlp = async () => {
    setYtdlpBusy(true);
    try {
      setYtdlpStatus(await apiInstallYtDlp());
    } catch (error) {
      setYtdlpStatus({
        available: false,
        source: null,
        version: null,
        error:
          error instanceof Error ? error.message : 'yt-dlp install/update failed.',
        path: null,
        ffmpegAvailable: false,
        ffmpegSource: null,
        ffmpegVersion: null,
        ffmpegPath: null,
      });
    } finally {
      setYtdlpBusy(false);
    }
  };

  const handleReset = () => {
    if (confirm('Reset all settings to defaults?')) {
      reset();
      setAppIdDraft(DEFAULT_DISCORD_APP_ID);
      setAppIdError(null);
    }
  };

  const bridgeLabel = checkingBridge
    ? 'Checking...'
    : bridgeStatus?.ok
      ? bridgeStatus.ready
        ? 'Connected'
        : 'Bridge online, Discord offline'
      : 'Offline';

  return (
    <div className="space-y-5 font-mono text-xs max-w-3xl">
      {/* Settings Header */}
      <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <h1 className="flex items-center gap-2 text-base font-bold text-[var(--term-text-bright)]">
          <AuroraLogo className="h-5 w-5 text-[var(--term-border-bright)]" />
          Settings
        </h1>
        <p className="text-[var(--term-text-muted)] text-xs mt-1 leading-relaxed">
          Configure appearance theme, Discord Rich Presence integration, and storage.
        </p>
      </div>

      {/* Appearance lives in the Marketplace */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Appearance &amp; Plugins
          </span>
          <span className="text-xs text-[var(--term-border-bright)]">
            Active: {activeTheme.name}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {activeTheme.swatches.map((color, index) => (
            <span
              key={`${color}-${index}`}
              className="h-5 w-10 border border-[var(--term-border)]"
              style={{ backgroundColor: color }}
              aria-hidden
            />
          ))}
        </div>

        <div className="border-t border-[var(--term-border)] pt-3 space-y-2">
          <span className="block font-semibold text-xs text-[var(--term-text-bright)]">
            Interface Style
          </span>
          <UiModeSelector />
        </div>

        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Theme galleries, plugin toggles, player colors, font size and the raw
          custom CSS editor have moved to the Marketplace.
        </p>

        <div className="flex flex-wrap gap-2 pt-1">
          <Link
            href="/marketplace?tab=themes"
            className={glass ? 'glass-pill-btn glass-pill-btn-primary px-3 py-1.5 font-semibold' : 'border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] px-3 py-1.5 font-semibold text-[var(--term-invert-text)]'}
          >
            {glass ? 'Open Themes' : '[ Open Themes ]'}
          </Link>
          <Link
            href="/marketplace"
            className={glass ? 'glass-pill-btn px-3 py-1.5' : 'border border-[var(--term-border)] px-3 py-1.5 text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
          >
            {glass ? 'Manage Plugins' : '[ Manage Plugins ]'}
          </Link>
          <Link
            href="/developers"
            className={glass ? 'glass-pill-btn px-3 py-1.5' : 'border border-[var(--term-border)] px-3 py-1.5 text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
          >
            {glass ? 'Developer Docs' : '[ Developer Docs ]'}
          </Link>
        </div>
      </section>

      <section className="space-y-3 border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="border-b border-[var(--term-border)] pb-2">
          <h2 className="text-sm font-semibold text-[var(--term-text-bright)]">
            Lyrics Display
          </h2>
        </div>
        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Choose the preferred lyrics script. Romanized lyrics are used only when
          Aurora can identify the language and produce a reliable local reading;
          otherwise the original lyrics remain visible.
        </p>
        <label className="flex flex-wrap items-center gap-3 text-xs">
          <span className="text-[var(--term-text-muted)]">Display mode</span>
          <select
            value={lyricsDisplayMode}
            onChange={(event) => {
              const mode = event.currentTarget.value;
              if (mode === 'original' || mode === 'romanized') {
                setLyricsDisplayMode(mode);
              }
            }}
            aria-label="Lyrics display mode"
            className={`h-9 min-w-48 border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)] ${glass ? 'glass-select rounded-full px-4' : ''}`}
          >
            <option value="original">Original lyrics</option>
            <option value="romanized">Romanized when supported</option>
          </select>
        </label>
      </section>

      <section className="space-y-3 border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="border-b border-[var(--term-border)] pb-2">
          <h2 className="text-sm font-semibold text-[var(--term-text-bright)]">
            Full Mode Visualization
          </h2>
        </div>
        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Show audio-reactive waves around the artwork and controls in Full Mode.
          Bass transients intensify the effects, quiet passages slow and calm
          them, and the idle animation keeps moving gently while paused.
        </p>
        {glass ? (
          <div className="flex items-center justify-between gap-3 text-xs text-[var(--term-text-bright)]">
            <span>Enable Full Mode audio visualization</span>
            <button
              type="button"
              role="switch"
              aria-checked={visualizationEnabled}
              aria-label="Enable Full Mode audio visualization"
              onClick={() => setVisualizationEnabled(!visualizationEnabled)}
              className={`ui-toggle ${visualizationEnabled ? 'ui-toggle-on' : ''}`}
            >
              <span className="ui-toggle-thumb" />
            </button>
          </div>
        ) : (
          <label className="flex items-center gap-2 text-xs text-[var(--term-text-bright)]">
            <input
              type="checkbox"
              checked={visualizationEnabled}
              onChange={(event) =>
                setVisualizationEnabled(event.currentTarget.checked)
              }
              className="accent-[var(--term-border-bright)]"
            />
            Enable Full Mode audio visualization
          </label>
        )}
      </section>

      <section className="space-y-3 border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="border-b border-[var(--term-border)] pb-2">
          <h2 className="text-sm font-semibold text-[var(--term-text-bright)]">
            Window Title Bar
          </h2>
        </div>
        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Choose Aurora’s custom terminal controls or the operating system’s
          native title bar. The change applies immediately and is saved locally.
        </p>
        <label className="flex flex-wrap items-center gap-3 text-xs">
          <span className="text-[var(--term-text-muted)]">Window controls</span>
          <select
            value={titleBarMode}
            onChange={(event) => {
              const mode = event.currentTarget.value;
              if (mode === 'custom' || mode === 'native') {
                setTitleBarMode(mode);
              }
            }}
            aria-label="Window title bar mode"
            className={`h-9 min-w-48 border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)] ${glass ? 'glass-select rounded-full px-4' : ''}`}
          >
            <option value="custom">Custom Aurora title bar</option>
            <option value="native">Native system title bar</option>
          </select>
        </label>
      </section>

      {/* Audio output */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex items-center justify-between border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Audio Output
          </span>
          <span className="text-xs text-[var(--term-text-muted)]">
            {audioOutputBusy
              ? 'Checking...'
              : audioOutput?.active_device_name
                ? `Active: ${audioOutput.active_device_name}`
                : 'No active output'}
          </span>
        </div>

        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Choose the playback device used by the native audio engine. Switching
          preserves the current position and falls back safely if a device disconnects.
        </p>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={
              audioOutput?.selected_device_id ??
              persistedAudioOutputId ??
              "__default__"
            }
            onChange={(event) => {
              const value = event.target.value;
              if (value === "__default__") {
                void handleSelectAudioOutput(null);
              } else {
                const device = audioOutput?.devices.find((item) => item.id === value);
                if (device) void handleSelectAudioOutput(device);
              }
            }}
            disabled={audioOutputBusy || !audioOutput}
            className={`h-9 min-w-64 max-w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)] ${glass ? 'glass-select rounded-full px-4' : ''}`}
            aria-label="Audio output device"
          >
            <option value="__default__">System default output</option>
            {persistedAudioOutputId &&
              persistedAudioOutputId !== "__default__" &&
              !audioOutput?.devices.some(
                (device) => device.id === persistedAudioOutputId
              ) && (
                <option value={persistedAudioOutputId} disabled>
                  {persistedAudioOutputName ?? 'Saved output'} (unavailable; retrying)
                </option>
              )}
            {audioOutput?.devices.map((device) => (
              <option
                key={device.id}
                value={device.id}
                disabled={!device.is_available}
              >
                {device.name}{device.is_default ? " (default)" : ""}
              </option>
            ))}
          </select>
          <Button
            variant="glass"
            size="md"
            onClick={() => void refreshAudioOutput()}
            disabled={audioOutputBusy}
          >
            {glass ? (audioOutputBusy ? 'Checking...' : 'Refresh Devices') : audioOutputBusy ? '[ Checking... ]' : '[ Refresh Devices ]'}
          </Button>
        </div>

        {audioOutput?.selected_device_name && (
          <p className="text-[11px] text-[var(--term-text-dim)]">
            Selected: {audioOutput.selected_device_name}
          </p>
        )}
        {persistedAudioOutputId &&
          persistedAudioOutputId !== "__default__" &&
          audioOutput &&
          !audioOutput.devices.some(
            (device) =>
              device.id === persistedAudioOutputId &&
              device.is_available
          ) && (
            <p className="text-[11px] text-amber-300">
              Saved output “{persistedAudioOutputName ?? 'device'}” is unavailable.
              Using a working output and retrying the saved preference.
            </p>
          )}
        {audioOutputMessage && (
          <p className="border border-amber-900 bg-amber-950/30 px-2 py-1 text-[11px] text-amber-300">
            {audioOutputMessage}
          </p>
        )}
      </section>

      {/* Track loudness */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Volume Normalization
          </span>
        </div>
        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Aurora analyzes decoded audio in the background and gently adjusts
          track loudness while preserving your master volume. A peak limiter
          helps prevent digital clipping; analysis is an RMS estimate, not
          ReplayGain or true-peak measurement.
        </p>
        {glass ? (
          <div className="flex items-center justify-between gap-3 text-xs text-[var(--term-text-bright)]">
            <span>Normalize track loudness</span>
            <button
              type="button"
              role="switch"
              aria-checked={volumeNormalizationEnabled}
              aria-label="Normalize track loudness"
              onClick={() =>
                setVolumeNormalizationEnabled(!volumeNormalizationEnabled)
              }
              className={`ui-toggle ${volumeNormalizationEnabled ? 'ui-toggle-on' : ''}`}
            >
              <span className="ui-toggle-thumb" />
            </button>
          </div>
        ) : (
          <label className="flex items-center gap-3 text-xs text-[var(--term-text-bright)]">
            <input
              type="checkbox"
              checked={volumeNormalizationEnabled}
              onChange={(event) =>
                setVolumeNormalizationEnabled(event.currentTarget.checked)
              }
              className="h-4 w-4 accent-[var(--term-border-bright)]"
            />
            Normalize track loudness
          </label>
        )}
      </section>

      {/* Discord RPC */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex items-center justify-between border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Discord Rich Presence
          </span>
          <span className="text-xs text-[var(--term-text-muted)]">
            Status: {discordEnabled ? 'Enabled' : 'Disabled'}
          </span>
        </div>

        <div className="flex items-center justify-between gap-4 py-1">
          <div>
            <div className="text-xs text-[var(--term-text-bright)]">
              Broadcast playing track
            </div>
            <p className="text-xs text-[var(--term-text-muted)] mt-0.5">
              Show the current track, artist, live progress, and action buttons on your Discord profile.
            </p>
          </div>
          <button
            onClick={() => setDiscordEnabled(!discordEnabled)}
            className={`px-3 py-1 border text-xs font-semibold transition-none ${
              discordEnabled
                ? glass
                  ? 'bg-[var(--glass-accent)] text-[var(--glass-accent-contrast)]'
                  : 'border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)]'
                : glass
                  ? 'border border-[var(--glass-border)] bg-[var(--glass-row)] text-[var(--glass-text-muted)]'
                  : 'border-[var(--term-border)] text-[var(--term-text-muted)] hover:text-white'
            }`}
          >
            {glass ? (discordEnabled ? 'Enabled' : 'Disabled') : discordEnabled ? '[ Enabled ]' : '[ Disabled ]'}
          </button>
        </div>

        <div className="space-y-2 border-t border-[var(--term-border)] pt-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs text-[var(--term-text-muted)]">
              Application mode:
            </span>
            <button
              type="button"
              onClick={() => {
                setDiscordMode('default');
                setAppIdError(null);
              }}
              className={`${glass ? 'rounded-full px-3 py-1.5 text-[11px]' : 'border px-2.5 py-1 text-[11px]'} font-semibold ${
                discordMode === 'default'
                  ? glass
                    ? 'bg-[var(--glass-accent)] text-[var(--glass-accent-contrast)]'
                    : 'border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)]'
                  : glass
                    ? 'border border-[var(--glass-border)] bg-[var(--glass-row)] text-[var(--glass-text-muted)]'
                    : 'border-[var(--term-border)] text-[var(--term-text-muted)]'
              }`}
            >
              {glass ? 'Default Aurora Client' : '[ DEFAULT AURORA CLIENT ]'}
            </button>
            <button
              type="button"
              onClick={() => {
                setDiscordMode('custom');
                setAppIdDraft(discordCustomAppId);
              }}
              className={`${glass ? 'rounded-full px-3 py-1.5 text-[11px]' : 'border px-2.5 py-1 text-[11px]'} font-semibold ${
                discordMode === 'custom'
                  ? glass
                    ? 'bg-[var(--glass-accent)] text-[var(--glass-accent-contrast)]'
                    : 'border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)]'
                  : glass
                    ? 'border border-[var(--glass-border)] bg-[var(--glass-row)] text-[var(--glass-text-muted)]'
                    : 'border-[var(--term-border)] text-[var(--term-text-muted)]'
              }`}
            >
              {glass ? 'Custom Client' : '[ CUSTOM CLIENT ]'}
            </button>
          </div>

          <label htmlFor="app-id" className="block text-xs text-[var(--term-text-muted)]">
            {discordMode === 'default' ? 'Default Aurora Client ID' : 'Custom Client ID'}
          </label>
          <div className="flex items-center gap-2">
            <input
              id="app-id"
              value={discordMode === 'default' ? DEFAULT_DISCORD_APP_ID : appIdDraft}
              onChange={(e) => {
                setAppIdDraft(e.target.value);
                if (appIdError) setAppIdError(null);
              }}
              readOnly={discordMode === 'default'}
              disabled={discordMode === 'default'}
              placeholder={DEFAULT_DISCORD_APP_ID}
              className="h-9 flex-1 rounded-none border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)] placeholder:text-[var(--term-text-dim)] focus:border-[var(--term-border-bright)] focus:outline-none disabled:opacity-60"
            />
            {discordMode === 'custom' && (
              <Button variant="primary" size="md" onClick={handleSaveAppId}>
                {glass ? (savedFlash ? 'Saved' : 'Save ID') : savedFlash ? '[ Saved! ]' : '[ Save ID ]'}
              </Button>
            )}
          </div>
          <p className="text-[11px] leading-relaxed text-[var(--term-text-dim)]">
            {discordMode === 'default'
              ? 'The fixed Aurora client ID is locked to prevent accidental edits. Rich Presence is enabled by default.'
              : 'Use a custom Discord application ID (17–20 digits). Invalid IDs fall back to the Aurora client.'}
          </p>
          {appIdError && (
            <p className="border border-red-900 bg-red-950/40 px-2 py-1 text-[11px] text-red-400">
              {appIdError}
            </p>
          )}
        </div>
      </section>

      {/* Native Discord IPC diagnostics */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex items-center justify-between border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Discord IPC
          </span>
          <span
            className={`text-xs ${
              bridgeStatus?.ok && bridgeStatus.ready
                ? 'text-[var(--term-border-bright)]'
                : 'text-[var(--term-text-muted)]'
            }`}
          >
            Status: {bridgeLabel}
          </span>
        </div>

        <p className="text-xs text-[var(--term-text-muted)] leading-relaxed">
          Aurora talks to the Discord desktop client directly over its local IPC
          socket. No bridge daemon or extra command is required. Start the
          Discord desktop app on this computer and leave Rich Presence enabled
          above.
        </p>

        <div className="border border-[var(--term-border)] bg-[var(--term-bg-input)] p-2.5 space-y-1.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[var(--term-text-muted)]">Transport:</span>
            <code className="text-[var(--term-text-bright)]">Unix socket (discord-ipc-*)</code>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[var(--term-text-muted)]">App ID:</span>
            <code className="text-[var(--term-border-bright)]">
              {bridgeStatus?.appId || discordAppId || DEFAULT_DISCORD_APP_ID}
            </code>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[var(--term-text-muted)]">Activity type:</span>
            <span className="text-[var(--term-text-bright)]">Listening (2)</span>
          </div>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <Button
            variant="primary"
            size="md"
            onClick={refreshBridgeStatus}
            disabled={checkingBridge}
          >
            {glass ? (checkingBridge ? 'Checking...' : 'Test Connection') : checkingBridge ? '[ Checking... ]' : '[ Test Connection ]'}
          </Button>
          <span className="text-[11px] text-[var(--term-text-dim)]">
            Discord desktop must be running.
          </span>
        </div>

        {bridgeStatus?.error && (
          <p className="text-[11px] text-amber-300 border border-amber-900 bg-amber-950/30 px-2 py-1">
            Discord IPC unavailable: {bridgeStatus.error}
          </p>
        )}

        <p className="text-[11px] text-[var(--term-text-dim)] leading-relaxed border-t border-[var(--term-border)] pt-2">
          Note: Discord&apos;s desktop client may hide buttons on your own profile
          popout. They are still sent to Discord and are visible to other users and
          on mobile clients. Upload the <code>auroramp_logo</code> and{' '}
          <code>aurora_logo</code> Rich Presence assets in the Discord Developer
          Portal if the images do not appear.
        </p>
      </section>

      {/* Media dependencies */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex items-center justify-between border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Media Dependencies
          </span>
          <span
            className={`text-xs ${
              ytdlpStatus?.available
                ? 'text-[var(--term-border-bright)]'
                : 'text-[var(--term-text-muted)]'
            }`}
          >
            {ytdlpStatus
              ? ytdlpStatus.available
                ? 'yt-dlp ready'
                : 'yt-dlp missing'
              : 'Not checked'}
          </span>
        </div>

        <p className="text-xs text-[var(--term-text-muted)] leading-relaxed">
          YouTube search uses YouTube Music directly. Downloads require the
          external <code className="text-[var(--term-border-bright)]">yt-dlp</code>{' '}
          and <code className="text-[var(--term-border-bright)]">ffmpeg</code>{' '}
          binaries. Use Install Dependencies for a guided one-click setup across
          Linux, Windows and macOS, or update the managed yt-dlp binary here.
        </p>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="primary"
            size="md"
            onClick={openDependencyInstaller}
          >
            {glass ? 'Install Dependencies' : '[ INSTALL DEPENDENCIES ]'}
          </Button>
          <Button
            variant="subtle"
            size="md"
            onClick={handleInstallYtDlp}
            disabled={ytdlpBusy}
          >
            {glass ? (ytdlpBusy ? 'Installing...' : 'Install / Update yt-dlp') : ytdlpBusy ? '[ Installing... ]' : '[ Install / Update yt-dlp ]'}
          </Button>
          <Button
            variant="subtle"
            size="md"
            onClick={handleCheckYtDlp}
            disabled={ytdlpBusy}
          >
            {glass ? (ytdlpBusy ? 'Checking...' : 'Check yt-dlp') : ytdlpBusy ? '[ Checking... ]' : '[ Check yt-dlp ]'}
          </Button>
          {ytdlpStatus && (
            <span className="text-[11px] text-[var(--term-text-dim)]">
              {ytdlpStatus.available
                ? `yt-dlp: ${ytdlpStatus.source ?? 'found'}${ytdlpStatus.version ? ` · ${ytdlpStatus.version}` : ''} · ffmpeg: ${ytdlpStatus.ffmpegAvailable ? (ytdlpStatus.ffmpegSource ?? 'ready') : 'missing'}`
                : ytdlpStatus.error}
            </span>
          )}
        </div>
      </section>

      {/* Linux desktop integration */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="flex items-center justify-between border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Linux Desktop Integration
          </span>
          <span className="text-xs text-[var(--term-text-muted)]">
            {integration ? `${integration.supportedMimeTypes.length} MIME types` : 'Checking...'}
          </span>
        </div>

        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          AuroraMP can be registered as the handler for MP3, OGG, FLAC, WAV,
          M4A, AAC, Opus and WebM audio. File associations are installed with the
          package; this action also writes a user desktop entry and uses
          <code className="mx-1 text-[var(--term-border-bright)]">xdg-mime</code>
          to make AuroraMP the default. On Wayland/COSMIC the file manager may
          require a re-login before it refreshes its associations.
        </p>

        {integration && (
          <div className="space-y-1 border border-[var(--term-border)] bg-[var(--term-bg-input)] p-2.5 text-[11px]">
            <div className="flex justify-between gap-3">
              <span className="text-[var(--term-text-muted)]">Desktop entry:</span>
              <code className="truncate text-[var(--term-text-bright)]">
                {integration.desktopFile}
              </code>
            </div>
            <div className="flex justify-between gap-3">
              <span className="text-[var(--term-text-muted)]">Current MP3 handler:</span>
              <code className="text-[var(--term-border-bright)]">
                {integration.defaults.find((item) => item.mime === 'audio/mpeg')?.desktopFile ?? 'none'}
              </code>
            </div>
            <div className="flex justify-between gap-3">
              <span className="text-[var(--term-text-muted)]">Supported:</span>
              <span className="text-[var(--term-text-bright)]">
                {integration.supportedExtensions.join(', ')}
              </span>
            </div>
          </div>
        )}

        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="primary"
            size="md"
            onClick={handleSetDefaultPlayer}
            disabled={integrationBusy}
          >
            {glass ? (integrationBusy ? 'Updating...' : 'Set as Default Music Player') : integrationBusy ? '[ Updating... ]' : '[ Set as Default Music Player ]'}
          </Button>
          {integration?.canRestoreDefaults && (
            <Button
              variant="glass"
              size="md"
              onClick={handleRestoreDefaultPlayer}
              disabled={integrationBusy}
            >
              {glass ? 'Restore Previous Associations' : '[ Restore Previous Associations ]'}
            </Button>
          )}
          <span className="text-[11px] text-[var(--term-text-dim)]">
            Uses xdg-mime and backs up previous associations so they can be restored safely.
          </span>
        </div>

        {integrationMessage && (
          <p className="border border-[var(--term-border)] bg-[var(--term-bg-input)] px-2 py-1 text-[11px] leading-relaxed text-[var(--term-text-muted)]">
            {integrationMessage}
          </p>
        )}
      </section>

      <section className="space-y-3 border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="border-b border-[var(--term-border)] pb-2">
          <h2 className="text-sm font-semibold text-[var(--term-text-bright)]">
            First-Launch Setup
          </h2>
        </div>
        <p className="text-xs leading-relaxed text-[var(--term-text-muted)]">
          Revisit the audio, equalizer, appearance, and library setup steps.
          Your current preferences will be shown and are changed only when you choose a new option.
        </p>
        <Button
          variant="glass"
          size="md"
          onClick={() => setOnboardingOpen(true)}
        >
          {glass ? 'Open Setup' : '[ Open Setup ]'}
        </Button>
      </section>

      {/* Storage & Reset */}
      <section className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-3">
        <div className="border-b border-[var(--term-border)] pb-2">
          <span className="font-semibold text-sm text-[var(--term-text-bright)]">
            Storage & Maintenance
          </span>
        </div>

        <div className="flex flex-wrap gap-2 pt-1">
          <Button variant="danger" size="md" onClick={handleClearLibrary}>
            {glass ? 'Wipe Library & Playlists' : '[ Wipe Library & Playlists ]'}
          </Button>
          <Button variant="glass" size="md" onClick={handleReset}>
            {glass ? 'Reset All Settings' : '[ Reset All Settings ]'}
          </Button>
        </div>
      </section>
    </div>
  );
}
