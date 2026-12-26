'use client';

import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { Button } from '@/components/ui/Button';
import { ImportButton } from '@/components/ImportButton';
import { EQUALIZER_PRESETS } from '@/lib/equalizer';
import {
  listAudioOutputDevices,
  setAudioOutputDevice,
  type AudioOutputState,
} from '@/lib/nativeAudio';
import { THEMES, themeById } from '@/lib/themes';
import { UiModeSelector } from '@/components/UiModeSelector';
import { AuroraLogo } from '@/components/AuroraLogo';
import { usePlayerStore } from '@/store/usePlayerStore';
import { cn } from '@/lib/utils';
import {
  X,
  ArrowLeft,
  ArrowRight,
  RefreshCw,
  Check,
} from 'lucide-react';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useToastStore } from '@/store/useToastStore';
import type { TitleBarMode } from '@/lib/windowDecorations';

const steps = [
  'Welcome',
  'Audio output',
  'Equalizer',
  'Appearance',
  'Lyrics display',
  'Music library',
  'Ready',
] as const;

export function OnboardingModal() {
  const [step, setStep] = useState(0);
  const [audioOutput, setAudioOutput] = useState<AudioOutputState | null>(null);
  const [audioBusy, setAudioBusy] = useState(true);
  const [audioError, setAudioError] = useState<string | null>(null);
  const dialogRef = useRef<HTMLElement>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);

  const audioOutputDeviceId = useSettingsStore((state) => state.audioOutputDeviceId);
  const audioOutputDeviceName = useSettingsStore((state) => state.audioOutputDeviceName);
  const setPersistedAudioOutput = useSettingsStore((state) => state.setAudioOutputDevice);
  const equalizerPreset = useSettingsStore((state) => state.equalizerPreset);
  const equalizerEnabled = useSettingsStore((state) => state.equalizerEnabled);
  const setEqualizerPreset = useSettingsStore((state) => state.setEqualizerPreset);
  const theme = useSettingsStore((state) => state.theme);
  const setTheme = useSettingsStore((state) => state.setTheme);
  const titleBarMode = useSettingsStore((state) => state.titleBarMode);
  const setTitleBarMode = useSettingsStore((state) => state.setTitleBarMode);
  const lyricsDisplayMode = useSettingsStore((state) => state.lyricsDisplayMode);
  const setLyricsDisplayMode = useSettingsStore(
    (state) => state.setLyricsDisplayMode
  );
  const uiMode = useSettingsStore((state) => state.uiMode);
  const glass = uiMode === 'glass';
  const tracks = usePlayerStore((state) => state.tracks);
  const setOnboardingOpen = useSettingsStore((state) => state.setOnboardingOpen);
  const completeOnboarding = useSettingsStore((state) => state.completeOnboarding);
  const showToast = useToastStore((state) => state.showToast);

  const refreshAudioOutput = async () => {
    setAudioBusy(true);
    setAudioError(null);
    try {
      setAudioOutput(await listAudioOutputDevices());
    } catch (error) {
      setAudioError(
        error instanceof Error ? error.message : 'Could not list audio output devices.'
      );
    } finally {
      setAudioBusy(false);
    }
  };

  useEffect(() => {
    let active = true;
    listAudioOutputDevices()
      .then((state) => {
        if (active) setAudioOutput(state);
      })
      .catch((error: unknown) => {
        if (active) {
          setAudioError(
            error instanceof Error ? error.message : 'Could not list audio output devices.'
          );
        }
      })
      .finally(() => {
        if (active) setAudioBusy(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    headingRef.current?.focus();
  }, [step]);

  const handleDialogKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key === 'Escape') {
      setOnboardingOpen(false);
      return;
    }

    if (event.key !== 'Tab' || !dialogRef.current) return;
    const focusable = Array.from(
      dialogRef.current.querySelectorAll<HTMLElement>(
        'button:not([disabled]), select:not([disabled]), input:not([disabled]), a[href]'
      )
    );
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    const activeIndex = focusable.indexOf(document.activeElement as HTMLElement);
    if (event.shiftKey && (activeIndex <= 0)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && activeIndex === focusable.length - 1) {
      event.preventDefault();
      first.focus();
    }
  };

  const selectAudioOutput = async (deviceId: string) => {
    setAudioBusy(true);
    setAudioError(null);
    try {
      const state = await setAudioOutputDevice(deviceId);
      setAudioOutput(state);
      setPersistedAudioOutput(
        state.selected_device_id,
        state.selected_device_name ??
          (deviceId === '__default__'
            ? null
            : state.devices.find((device) => device.id === deviceId)?.name ?? null)
      );
    } catch (error) {
      setAudioError(
        error instanceof Error ? error.message : 'Could not change the audio output device.'
      );
    } finally {
      setAudioBusy(false);
    }
  };

  const closeWithoutCompleting = () => setOnboardingOpen(false);

  const selectedPresetName =
    equalizerPreset === 'custom'
      ? 'Custom'
      : EQUALIZER_PRESETS.find((preset) => preset.id === equalizerPreset)?.name ?? 'Flat';
  const selectedAudioId = audioOutputDeviceId ?? '__default__';
  const activeOutputLabel = audioOutput?.active_device_name ??
    (selectedAudioId === '__default__'
      ? 'Default system device'
      : audioOutputDeviceName ?? 'Unavailable');
  const savedDeviceIsMissing =
    audioOutput !== null &&
    selectedAudioId !== '__default__' &&
    !audioOutput?.devices.some(
      (device) => device.id === selectedAudioId && device.is_available
    );

  return (
    <div
      className={cn(
        'fixed inset-0 z-[1000] flex items-center justify-center overflow-hidden p-3 sm:p-6',
        glass ? 'glass-modal-backdrop' : 'bg-black/75'
      )}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) closeWithoutCompleting();
      }}
    >
      <section
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="onboarding-title"
        aria-describedby="onboarding-description"
        onKeyDown={handleDialogKeyDown}
        className={cn(
          'w-full border font-mono text-xs shadow-2xl',
          glass
            ? 'glass-modal-panel flex max-h-[calc(100vh-48px)] max-w-[760px] flex-col overflow-hidden'
            : 'max-w-3xl border-[var(--term-border-bright)] bg-[var(--term-bg-panel)]'
        )}
      >
        <header
          className={cn(
            'flex shrink-0 items-start justify-between gap-4 border-b border-[var(--term-border)]',
            glass ? 'glass-modal-header px-5 py-4 sm:px-7' : 'p-4 sm:p-5'
          )}
        >
          <div className="min-w-0">
            {glass ? (
              <p className="text-[11px] font-medium text-[var(--glass-text-muted)]">
                First-Launch Setup
              </p>
            ) : (
              <p className="text-[10px] uppercase tracking-[0.2em] text-[var(--term-text-dim)]">
                AuroraMP / First-Launch Setup
              </p>
            )}
            <h1
              id="onboarding-title"
              ref={headingRef}
              tabIndex={-1}
              className={cn(
                'outline-none',
                glass
                  ? 'glass-modal-title mt-0.5 text-lg font-semibold tracking-tight text-[var(--glass-text)]'
                  : 'mt-1 text-base font-semibold text-[var(--term-text-bright)]'
              )}
            >
              {steps[step]}
            </h1>
          </div>
          {glass ? (
            <button
              type="button"
              onClick={closeWithoutCompleting}
              className="glass-modal-close"
              aria-label="Close setup without completing"
            >
              <X className="h-4 w-4" />
            </button>
          ) : (
            <button
              type="button"
              onClick={closeWithoutCompleting}
              className="border border-[var(--term-border)] px-2 py-1 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
              aria-label="Close setup without completing"
            >
              [ CLOSE ]
            </button>
          )}
        </header>

        {glass && (
          <div className="shrink-0 px-5 pt-4 sm:px-7">
            <div className="glass-stepper" aria-label="Setup progress">
              <div className="flex items-center gap-1.5">
                {steps.map((label, index) => (
                  <span
                    key={label}
                    aria-hidden
                    className={cn(
                      'glass-stepper-dot',
                      index < step && 'glass-stepper-dot-done',
                      index === step && 'glass-stepper-dot-active'
                    )}
                  />
                ))}
              </div>
              <span className="ml-auto flex items-center gap-1.5 text-[11px] font-medium text-[var(--glass-text-muted)]">
                <span className="tabular-nums text-[var(--glass-text)]">
                  {step + 1} / {steps.length}
                </span>
                <span className="text-[var(--glass-border-strong)]">·</span>
                <span className="text-[var(--glass-text)]">{steps[step]}</span>
              </span>
            </div>
          </div>
        )}

        <div
          id="onboarding-description"
          aria-live="polite"
          className={cn(
            glass
              ? 'glass-modal-body min-h-0 flex-1 space-y-5 overflow-y-auto px-5 py-5 sm:px-7 sm:py-6'
              : 'space-y-5 p-4 sm:p-6'
          )}
        >
          {!glass && (
            <ol
              aria-label="Setup progress"
              className="grid grid-cols-3 gap-1 sm:grid-cols-7"
            >
              {steps.map((label, index) => (
                <li
                  key={label}
                  aria-current={index === step ? 'step' : undefined}
                  className={`border px-2 py-1.5 text-center text-[10px] ${
                    index === step
                      ? 'border-[var(--term-border-bright)] text-[var(--term-text-bright)]'
                      : index < step
                        ? 'border-[var(--term-border)] text-[var(--term-text-muted)]'
                        : 'border-[var(--term-border)] text-[var(--term-text-dim)]'
                  }`}
                >
                  {index + 1}. {label}
                </li>
              ))}
            </ol>
          )}

          {step === 0 && (
            glass ? (
              <div className="flex flex-col items-center space-y-4 py-4 text-center">
                <AuroraLogo
                  variant="tile"
                  className="h-16 w-16 text-[var(--glass-accent)] drop-shadow-[0_0_24px_var(--glass-accent-glow)]"
                />
                <p className="max-w-md text-sm leading-relaxed text-[var(--glass-text)]">
                  Welcome to Aurora. Set up a few playback and appearance
                  preferences now, or skip and change them later in Settings.
                </p>
                <p className="max-w-md text-[12px] leading-relaxed text-[var(--glass-text-muted)]">
                  Nothing is changed until you make a selection. You can close
                  this setup at any time and return to it from Settings.
                </p>
              </div>
            ) : (
              <div className="space-y-3">
                <AuroraLogo className="h-10 w-10 text-[var(--term-border-bright)]" />
                <p className="text-sm leading-relaxed text-[var(--term-text-bright)]">
                  Welcome to Aurora. Set up a few playback and appearance preferences
                  now, or skip and change them later in Settings.
                </p>
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  Nothing is changed until you make a selection. You can close this
                  setup at any time and return to it from Settings.
                </p>
              </div>
            )
          )}

          {step === 1 && (
            <div className="space-y-3">
              <p className="leading-relaxed text-[var(--term-text-muted)]">
                Choose the output used by Aurora’s native audio engine. The saved
                preference is restored at startup; if a device is unavailable,
                Aurora falls back while retaining your choice.
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <label htmlFor="onboarding-audio-output" className="sr-only">
                  Audio output device
                </label>
                <select
                  id="onboarding-audio-output"
                  value={selectedAudioId}
                  onChange={(event) => void selectAudioOutput(event.currentTarget.value)}
                  disabled={audioBusy || !audioOutput}
                  className={cn(
                    'min-w-0 flex-1 border border-[var(--term-border)] bg-[var(--term-bg-input)] text-xs text-[var(--term-text-bright)]',
                    glass
                      ? 'glass-select h-11 rounded-full px-4 text-[13px] !border-[var(--glass-border-strong)]'
                      : 'h-10 px-3'
                  )}
                >
                  <option value="__default__">System Default</option>
                  {savedDeviceIsMissing && (
                    <option value={selectedAudioId} disabled>
                      Saved device unavailable: {audioOutputDeviceName ?? selectedAudioId}
                    </option>
                  )}
                  {audioOutput?.devices
                    .filter(
                      (device) =>
                        !savedDeviceIsMissing || device.id !== selectedAudioId
                    )
                    .map((device) => (
                    <option
                      key={device.id}
                      value={device.id}
                      disabled={!device.is_available}
                    >
                      {device.name}
                      {device.is_default ? ' (System Default)' : ''}
                      {!device.is_available ? ' (Unavailable)' : ''}
                    </option>
                    ))}
                </select>
                {glass ? (
                  <button
                    type="button"
                    onClick={() => void refreshAudioOutput()}
                    disabled={audioBusy}
                    className="glass-pill-btn shrink-0 disabled:opacity-40"
                  >
                    <RefreshCw className={cn('h-3.5 w-3.5', audioBusy && 'animate-spin')} />
                    {audioBusy ? 'Checking…' : 'Refresh'}
                  </button>
                ) : (
                  <Button
                    variant="subtle"
                    size="md"
                    onClick={() => void refreshAudioOutput()}
                    disabled={audioBusy}
                  >
                    {audioBusy ? '[ Checking... ]' : '[ Refresh ]'}
                  </Button>
                )}
              </div>
              <p
                className={cn(
                  glass
                    ? 'glass-pill w-fit text-[11px] text-[var(--glass-text-muted)]'
                    : 'text-[10px] text-[var(--term-text-dim)]'
                )}
              >
                Active output:{' '}
                {audioOutput
                  ? activeOutputLabel
                  : audioBusy
                    ? 'Checking audio devices…'
                    : 'Default system device'}
              </p>
              {savedDeviceIsMissing && (
                <p
                  className={cn(
                    'text-[11px] leading-relaxed text-amber-400',
                    glass && 'glass-info-banner !text-amber-300'
                  )}
                >
                  The saved device is not connected. System Default is currently used;
                  Aurora will retry the saved preference when it becomes available.
                </p>
              )}
              {audioError && (
                <p
                  role="alert"
                  className={cn(
                    'border border-red-800 px-3 py-2 text-red-300',
                    glass && 'rounded-xl border-red-500/40 bg-red-500/10'
                  )}
                >
                  {audioError}
                </p>
              )}
            </div>
          )}

          {step === 2 && (
            <div className="space-y-4">
              <p className="leading-relaxed text-[var(--term-text-muted)]">
                Choose a profile for the existing native 10-band equalizer. Selecting
                a preset applies it to audio processing immediately.
              </p>
              <label className="block max-w-md space-y-2">
                {glass ? (
                  <span className="glass-pill inline-flex text-[11px] text-[var(--glass-text-muted)]">
                    Current profile: {selectedPresetName}
                    {equalizerEnabled ? ' · Enabled' : ' · Bypassed'}
                  </span>
                ) : (
                  <span className="block text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                    Current profile: {selectedPresetName}
                    {equalizerEnabled ? ' · Enabled' : ' · Bypassed'}
                  </span>
                )}
                <select
                  value={equalizerPreset}
                  onChange={(event) => {
                    const selected = EQUALIZER_PRESETS.find(
                      (preset) => preset.id === event.currentTarget.value
                    );
                    if (selected) setEqualizerPreset(selected.id);
                  }}
                  className={cn(
                    'w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] text-xs text-[var(--term-text-bright)]',
                    glass
                      ? 'glass-select h-11 rounded-full px-4 text-[13px] !border-[var(--glass-border-strong)]'
                      : 'h-10 px-3'
                  )}
                  aria-label="Equalizer preset"
                >
                  {EQUALIZER_PRESETS.map((preset) => (
                    <option key={preset.id} value={preset.id}>
                      {preset.name}
                    </option>
                  ))}
                  {equalizerPreset === 'custom' && (
                    <option value="custom" disabled>
                      Custom (current settings retained)
                    </option>
                  )}
                </select>
              </label>
              {equalizerPreset === 'custom' && (
                <p className="text-[11px] leading-relaxed text-[var(--term-text-muted)]">
                  Your custom band values are unchanged unless you select a preset.
                  Detailed controls are available from Marketplace → Plugins → Equalizer.
                </p>
              )}
            </div>
          )}

          {step === 3 && (
            <div className="space-y-4">
              <p className="leading-relaxed text-[var(--term-text-muted)]">
                Select an existing Aurora theme and choose between Aurora’s custom
                controls or your operating system’s native title bar.
              </p>
              <fieldset className="space-y-2">
                <legend className={cn(
                  'mb-2',
                  glass
                    ? 'text-[11px] font-medium text-[var(--glass-text-muted)]'
                    : 'text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]'
                )}>
                  Color theme
                </legend>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  {THEMES.map((preset) => {
                    const selected = theme === preset.id;
                    return (
                      <label
                        key={preset.id}
                        className={cn(
                          'cursor-pointer',
                          glass
                            ? cn(
                                'glass-theme-pick',
                                selected && 'glass-theme-pick-active'
                              )
                            : cn(
                                'flex items-center gap-3 border p-3',
                                selected
                                  ? 'border-[var(--term-border-bright)]'
                                  : 'border-[var(--term-border)]'
                              )
                        )}
                      >
                        <input
                          type="radio"
                          name="onboarding-theme"
                          value={preset.id}
                          checked={selected}
                          onChange={() => setTheme(preset.id)}
                          className={glass ? 'sr-only' : 'accent-[var(--term-border-bright)]'}
                        />
                        <span className={cn('min-w-0 flex-1', !glass && 'flex items-center gap-3')}>
                          <span className={cn('block', glass && 'text-[13px] font-medium text-[var(--glass-text)]')}>
                            {preset.name}
                          </span>
                          <span className={cn('block text-[10px]', glass ? 'mt-0.5 text-[var(--glass-text-muted)]' : 'text-[var(--term-text-dim)]')}>
                            {preset.description}
                          </span>
                        </span>
                        <span
                          aria-hidden
                          className={cn(
                            'shrink-0 border border-[var(--term-border)]',
                            glass ? 'h-8 w-8 rounded-full !border-[var(--glass-border-strong)]' : 'h-6 w-6'
                          )}
                          style={{ backgroundColor: preset.accent }}
                        />
                        {glass && selected && (
                          <span className="glass-onboarding-check grid h-5 w-5 shrink-0 place-items-center rounded-full bg-[var(--glass-accent)] text-[var(--glass-accent-contrast)]">
                            <Check className="h-3 w-3" strokeWidth={2.4} />
                          </span>
                        )}
                      </label>
                    );
                  })}
                </div>
              </fieldset>
              <div className="space-y-2">
                <span className={cn(
                  'block',
                  glass
                    ? 'text-[11px] font-medium text-[var(--glass-text-muted)]'
                    : 'text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]'
                )}>
                  Interface style
                </span>
                <UiModeSelector />
              </div>
              {glass ? (
                <div className="space-y-2">
                  <span className="block text-[11px] font-medium text-[var(--glass-text-muted)]">
                    Window title bar
                  </span>
                  <div className="glass-segmented" role="radiogroup" aria-label="Window title bar">
                    {(['custom', 'native'] as const).map((mode: TitleBarMode) => (
                      <label
                        key={mode}
                        className={cn(
                          'glass-segment',
                          titleBarMode === mode && 'glass-segment-active'
                        )}
                      >
                        <input
                          type="radio"
                          name="onboarding-title-bar"
                          value={mode}
                          checked={titleBarMode === mode}
                          onChange={() => setTitleBarMode(mode)}
                          className="sr-only"
                        />
                        {mode === 'custom' ? 'Aurora custom' : 'Native system'}
                      </label>
                    ))}
                  </div>
                </div>
              ) : (
                <fieldset className="flex flex-wrap gap-3">
                  <legend className="mb-2 w-full text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                    Window title bar
                  </legend>
                  {(['custom', 'native'] as const).map((mode: TitleBarMode) => (
                    <label
                      key={mode}
                      className="flex items-center gap-2 border border-[var(--term-border)] px-3 py-2"
                    >
                      <input
                        type="radio"
                        name="onboarding-title-bar"
                        value={mode}
                        checked={titleBarMode === mode}
                        onChange={() => setTitleBarMode(mode)}
                        className="accent-[var(--term-border-bright)]"
                      />
                      {mode === 'custom' ? 'Aurora custom' : 'Native system'}
                    </label>
                  ))}
                </fieldset>
              )}
            </div>
          )}

          {step === 4 && (
            <div className="space-y-4">
              <p className="leading-relaxed text-[var(--term-text-muted)]">
                Choose how lyrics are displayed across songs. Romanization is
                available only for supported languages when Aurora can determine
                reliable readings; otherwise the original text is shown.
              </p>
              {glass ? (
                <div className="space-y-2" role="radiogroup" aria-label="Lyrics display">
                  <span className="block text-[11px] font-medium text-[var(--glass-text-muted)]">
                    Lyrics language / display
                  </span>
                  {([
                    ['original', 'Original lyrics', 'Show lyrics in their original language and script.'],
                    ['romanized', 'Romanized when supported', 'Show a readable romanized version when the language can be detected reliably.'],
                  ] as const).map(([mode, label, helper]) => (
                    <label
                      key={mode}
                      className={cn(
                        'glass-option-card',
                        lyricsDisplayMode === mode && 'glass-option-card-active'
                      )}
                    >
                      <input
                        type="radio"
                        name="onboarding-lyrics-display"
                        value={mode}
                        checked={lyricsDisplayMode === mode}
                        onChange={() => setLyricsDisplayMode(mode)}
                        className="sr-only"
                      />
                      <span
                        aria-hidden
                        className={cn(
                          'mt-0.5 grid h-4 w-4 shrink-0 place-items-center rounded-full border',
                          lyricsDisplayMode === mode
                            ? 'border-[var(--glass-accent)] bg-[var(--glass-accent)]'
                            : 'border-[var(--glass-border-strong)]'
                        )}
                      >
                        {lyricsDisplayMode === mode && (
                          <span className="h-1.5 w-1.5 rounded-full bg-[var(--glass-accent-contrast)]" />
                        )}
                      </span>
                      <span className="min-w-0">
                        <span className="block text-[13px] font-medium text-[var(--glass-text)]">
                          {label}
                        </span>
                        <span className="mt-0.5 block text-[11px] leading-relaxed text-[var(--glass-text-muted)]">
                          {helper}
                        </span>
                      </span>
                    </label>
                  ))}
                </div>
              ) : (
                <fieldset className="space-y-2">
                  <legend className="text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                    Lyrics language / display
                  </legend>
                  {([
                    ['original', 'Original lyrics'],
                    ['romanized', 'Romanized when supported'],
                  ] as const).map(([mode, label]) => (
                    <label
                      key={mode}
                      className="flex items-center gap-2 border border-[var(--term-border)] px-3 py-2"
                    >
                      <input
                        type="radio"
                        name="onboarding-lyrics-display"
                        value={mode}
                        checked={lyricsDisplayMode === mode}
                        onChange={() => setLyricsDisplayMode(mode)}
                        className="accent-[var(--term-border-bright)]"
                      />
                      {label}
                    </label>
                  ))}
                </fieldset>
              )}
            </div>
          )}

          {step === 5 && (
            <div className="space-y-4">
              <p className="leading-relaxed text-[var(--term-text-muted)]">
                Import audio files or a folder of audio files into your library now,
                or skip this step and import later from the Library.
              </p>
              <p
                className={cn(
                  'leading-relaxed',
                  glass
                    ? 'glass-info-banner text-[12px]'
                    : 'border-l-2 border-[var(--term-border-bright)] pl-3 text-[10px] text-[var(--term-text-dim)]'
                )}
              >
                Folder selection imports the files once; Aurora does not watch the
                original folder for future changes.
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <ImportButton />
                {glass && (
                  <span className="glass-pill text-[11px] text-[var(--glass-text-muted)]">
                    {tracks.length} {tracks.length === 1 ? 'track' : 'tracks'} in library
                  </span>
                )}
              </div>
            </div>
          )}

          {step === 6 && (
            glass ? (
              <div className="space-y-4">
                <div className="space-y-1">
                  <p className="text-sm font-semibold text-[var(--glass-text)]">
                    Aurora is ready.
                  </p>
                  <p className="text-[12px] leading-relaxed text-[var(--glass-text-muted)]">
                    You can change these preferences later in Settings, and configure
                    detailed equalizer bands from the Equalizer plugin.
                  </p>
                </div>
                <div className="glass-summary-grid">
                  {[
                    ['UI Style', uiMode === 'glass' ? 'Liquid Glass' : 'Audio Terminal (Classic)'],
                    ['Theme', themeById(theme).name],
                    ['Audio Output', audioOutput ? activeOutputLabel : 'Default system device'],
                    ['Equalizer', `${selectedPresetName}${equalizerEnabled ? ' · Enabled' : ' · Bypassed'}`],
                    ['Lyrics Mode', lyricsDisplayMode === 'original' ? 'Original lyrics' : 'Romanized when supported'],
                    ['Title Bar', titleBarMode === 'custom' ? 'Aurora custom' : 'Native system'],
                    ['Library', `${tracks.length} ${tracks.length === 1 ? 'track' : 'tracks'}`],
                  ].map(([label, value]) => (
                    <div key={label} className="glass-summary-item">
                      <span className="block text-[10px] font-medium uppercase tracking-wide text-[var(--glass-text-muted)]">
                        {label}
                      </span>
                      <span className="mt-0.5 block text-[12px] font-medium text-[var(--glass-text)]">
                        {value}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            ) : (
              <div className="space-y-3">
                <p className="text-sm leading-relaxed text-[var(--term-text-bright)]">
                  Aurora is ready.
                </p>
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  You can change these preferences later in Settings, and configure
                  detailed equalizer bands from the Equalizer plugin.
                </p>
              </div>
            )
          )}
        </div>

        <footer
          className={cn(
            'flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-[var(--term-border)]',
            glass ? 'glass-modal-footer p-4 sm:px-7' : 'p-4 sm:px-6'
          )}
        >
          <div className="flex items-center gap-2">
            {step > 0 && (
              glass ? (
                <button
                  type="button"
                  onClick={() => setStep(step - 1)}
                  className="glass-pill-btn"
                >
                  <ArrowLeft className="h-3.5 w-3.5" />
                  Back
                </button>
              ) : (
                <Button variant="subtle" size="md" onClick={() => setStep(step - 1)}>
                  [ Back ]
                </Button>
              )
            )}
            {step < steps.length - 1 && (
              glass ? (
                <button
                  type="button"
                  onClick={() => {
                    completeOnboarding();
                    showToast('Setup skipped. You can revisit these preferences in Settings.');
                  }}
                  className="px-2 py-1.5 text-[12px] text-[var(--glass-text-muted)] transition-opacity hover:text-[var(--glass-text)]"
                >
                  Skip setup
                </button>
              ) : (
                <Button
                  variant="ghost"
                  size="md"
                  onClick={() => {
                    completeOnboarding();
                    showToast('Setup skipped. You can revisit these preferences in Settings.');
                  }}
                >
                  [ Skip setup ]
                </Button>
              )
            )}
          </div>
          {step < steps.length - 1 ? (
            glass ? (
              <button
                type="button"
                onClick={() => setStep(step + 1)}
                className="glass-pill-btn glass-pill-btn-primary"
              >
                Continue
                <ArrowRight className="h-3.5 w-3.5" />
              </button>
            ) : (
              <Button
                variant="primary"
                size="md"
                onClick={() => setStep(step + 1)}
              >
                [ Continue ]
              </Button>
            )
          ) : (
            glass ? (
              <button
                type="button"
                onClick={() => {
                  completeOnboarding();
                  showToast('Setup complete. You can revisit these preferences in Settings.');
                }}
                className="glass-pill-btn glass-pill-btn-primary"
              >
                <Check className="h-3.5 w-3.5" />
                Finish
              </button>
            ) : (
              <Button
                variant="primary"
                size="md"
                onClick={() => {
                  completeOnboarding();
                  showToast('Setup complete. You can revisit these preferences in Settings.');
                }}
              >
                [ Finish ]
              </Button>
            )
          )}
        </footer>
      </section>
    </div>
  );
}
