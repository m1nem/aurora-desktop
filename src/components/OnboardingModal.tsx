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
import { THEMES } from '@/lib/themes';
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
  const savedDeviceIsMissing =
    audioOutput !== null &&
    selectedAudioId !== '__default__' &&
    !audioOutput?.devices.some(
      (device) => device.id === selectedAudioId && device.is_available
    );

  return (
    <div
      className="fixed inset-0 z-[1000] flex items-center justify-center overflow-y-auto bg-black/75 p-3 sm:p-6"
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
        className="w-full max-w-3xl border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)] font-mono text-xs shadow-2xl"
      >
        <header className="flex items-start justify-between gap-4 border-b border-[var(--term-border)] p-4 sm:p-5">
          <div>
            <p className="text-[10px] uppercase tracking-[0.2em] text-[var(--term-text-dim)]">
              AuroraMP / First-Launch Setup
            </p>
            <h1
              id="onboarding-title"
              ref={headingRef}
              tabIndex={-1}
              className="mt-1 text-base font-semibold text-[var(--term-text-bright)] outline-none"
            >
              {steps[step]}
            </h1>
          </div>
          <button
            type="button"
            onClick={closeWithoutCompleting}
            className="border border-[var(--term-border)] px-2 py-1 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
            aria-label="Close setup without completing"
          >
            [ CLOSE ]
          </button>
        </header>

        <div className="space-y-5 p-4 sm:p-6">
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

          <div id="onboarding-description" aria-live="polite" className="min-h-40">
            {step === 0 && (
              <div className="space-y-3">
                <p className="text-sm leading-relaxed text-[var(--term-text-bright)]">
                  Welcome to Aurora. Set up a few playback and appearance preferences
                  now, or skip and change them later in Settings.
                </p>
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  Nothing is changed until you make a selection. You can close this
                  setup at any time and return to it from Settings.
                </p>
              </div>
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
                    className="h-10 min-w-0 flex-1 border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)]"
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
                  <Button
                    variant="subtle"
                    size="md"
                    onClick={() => void refreshAudioOutput()}
                    disabled={audioBusy}
                  >
                    {audioBusy ? '[ Checking... ]' : '[ Refresh ]'}
                  </Button>
                </div>
                {audioOutput && (
                  <p className="text-[10px] text-[var(--term-text-dim)]">
                    Active output: {audioOutput.active_device_name ?? 'Not available'}
                  </p>
                )}
                {savedDeviceIsMissing && (
                  <p className="text-[10px] text-amber-400">
                    The saved device is not connected. System Default is currently used;
                    Aurora will retry the saved preference when it becomes available.
                  </p>
                )}
                {audioError && (
                  <p role="alert" className="border border-red-800 px-3 py-2 text-red-300">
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
                  <span className="block text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                    Current profile: {selectedPresetName}
                    {equalizerEnabled ? ' · Enabled' : ' · Bypassed'}
                  </span>
                  <select
                    value={equalizerPreset}
                    onChange={(event) => {
                      const selected = EQUALIZER_PRESETS.find(
                        (preset) => preset.id === event.currentTarget.value
                      );
                      if (selected) setEqualizerPreset(selected.id);
                    }}
                    className="h-10 w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)]"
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
                  <p className="text-[10px] text-[var(--term-text-dim)]">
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
                  <legend className="mb-2 text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                    Color theme
                  </legend>
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    {THEMES.map((preset) => (
                      <label
                        key={preset.id}
                        className={`flex cursor-pointer items-center gap-3 border p-3 ${
                          theme === preset.id
                            ? 'border-[var(--term-border-bright)]'
                            : 'border-[var(--term-border)]'
                        }`}
                      >
                        <input
                          type="radio"
                          name="onboarding-theme"
                          value={preset.id}
                          checked={theme === preset.id}
                          onChange={() => setTheme(preset.id)}
                          className="accent-[var(--term-border-bright)]"
                        />
                        <span className="min-w-0 flex-1">
                          <span className="block text-[var(--term-text-bright)]">
                            {preset.name}
                          </span>
                          <span className="block text-[10px] text-[var(--term-text-dim)]">
                            {preset.description}
                          </span>
                        </span>
                        <span
                          aria-hidden
                          className="h-6 w-6 shrink-0 border border-[var(--term-border)]"
                          style={{ backgroundColor: preset.accent }}
                        />
                      </label>
                    ))}
                  </div>
                </fieldset>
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
              </div>
            )}

            {step === 4 && (
              <div className="space-y-4">
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  Choose how lyrics are displayed across songs. Romanization is
                  available only for supported languages when Aurora can determine
                  reliable readings; otherwise the original text is shown.
                </p>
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
              </div>
            )}

            {step === 5 && (
              <div className="space-y-4">
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  Import audio files or a folder of audio files into your library now,
                  or skip this step and import later from the Library.
                </p>
                <p className="border-l-2 border-[var(--term-border-bright)] pl-3 text-[10px] leading-relaxed text-[var(--term-text-dim)]">
                  Folder selection imports the files once; Aurora does not watch the
                  original folder for future changes.
                </p>
                <ImportButton />
              </div>
            )}

            {step === 6 && (
              <div className="space-y-3">
                <p className="text-sm leading-relaxed text-[var(--term-text-bright)]">
                  Aurora is ready.
                </p>
                <p className="leading-relaxed text-[var(--term-text-muted)]">
                  You can change these preferences later in Settings, and configure
                  detailed equalizer bands from the Equalizer plugin.
                </p>
              </div>
            )}
          </div>
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--term-border)] p-4 sm:px-6">
          <div className="flex gap-2">
            {step > 0 && (
              <Button variant="subtle" size="md" onClick={() => setStep(step - 1)}>
                [ Back ]
              </Button>
            )}
            {step < steps.length - 1 && (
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
            )}
          </div>
          {step < steps.length - 1 ? (
            <Button
              variant="primary"
              size="md"
              onClick={() => setStep(step + 1)}
            >
              [ Continue ]
            </Button>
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
          )}
        </footer>
      </section>
    </div>
  );
}
