'use client';

import { useEffect } from 'react';
import {
  EQUALIZER_BANDS,
  EQUALIZER_MAX_GAIN_DB,
  EQUALIZER_MIN_GAIN_DB,
  EQUALIZER_PRESETS,
} from '@/lib/equalizer';
import { useSettingsStore } from '@/store/useSettingsStore';
import { X, RotateCcw } from 'lucide-react';

export function EqualizerSettingsModal({ onClose }: { onClose: () => void }) {
  const enabled = useSettingsStore((state) => state.equalizerEnabled);
  const gains = useSettingsStore((state) => state.equalizerGains);
  const preset = useSettingsStore((state) => state.equalizerPreset);
  const setEnabled = useSettingsStore((state) => state.setEqualizerEnabled);
  const setGain = useSettingsStore((state) => state.setEqualizerGain);
  const setPreset = useSettingsStore((state) => state.setEqualizerPreset);
  const reset = useSettingsStore((state) => state.resetEqualizer);
  const glass = useSettingsStore((state) => state.uiMode) === 'glass';

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [onClose]);

  return (
    <div
      className={`${glass ? 'glass-modal-backdrop' : ''} fixed inset-0 z-[100] flex items-start justify-center overflow-y-auto p-3 sm:p-6 ${glass ? '' : 'bg-black/70'}`}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="equalizer-settings-title"
        className={`${glass ? 'glass-modal-panel mt-4 flex max-h-[calc(100vh-48px)] w-full max-w-3xl flex-col overflow-hidden' : 'mt-8 w-full max-w-3xl border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)]'} font-mono text-xs`}
      >
        <header className={`glass-modal-header flex shrink-0 items-start justify-between gap-3 border-b border-[var(--term-border)] p-4 sm:px-6`}>
          <div>
            <div className={glass ? 'text-[11px] text-[var(--glass-text-muted)]' : 'text-[10px] uppercase tracking-[0.25em] text-[var(--term-text-dim)]'}>
              {glass ? 'Marketplace · Equalizer' : 'AuroraMP / Marketplace / Plugins / Equalizer'}
            </div>
            <h2
              id="equalizer-settings-title"
              className={`mt-0.5 ${glass ? 'glass-modal-title text-base font-semibold text-[var(--glass-text)]' : 'mt-1 text-sm font-semibold text-[var(--term-text-bright)]'}`}
            >
              Equalizer Settings
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close equalizer settings"
            className={glass ? 'glass-modal-close' : 'border border-[var(--term-border)] px-2 py-1 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
          >
            {glass ? <X className="h-4 w-4" /> : '[ CLOSE ]'}
          </button>
        </header>

        <div className={`glass-modal-body min-h-0 flex-1 space-y-4 overflow-y-auto p-4 sm:px-6 sm:py-5`}>
          <div className="flex flex-wrap items-center justify-between gap-3">
            {glass ? (
              <div className="flex items-center gap-2 text-[12px] text-[var(--glass-text)]">
                <button
                  type="button"
                  role="switch"
                  aria-checked={enabled}
                  aria-label="Enable real-time equalizer"
                  onClick={() => setEnabled(!enabled)}
                  className={`ui-toggle ${enabled ? 'ui-toggle-on' : ''}`}
                >
                  <span className="ui-toggle-thumb" />
                </button>
                Enable real-time equalizer
              </div>
            ) : (
              <label className="flex items-center gap-2 text-[11px] text-[var(--term-text-bright)]">
                <input
                  type="checkbox"
                  checked={enabled}
                  onChange={(event) => setEnabled(event.currentTarget.checked)}
                  className="accent-[var(--term-border-bright)]"
                />
                Enable real-time equalizer
              </label>
            )}
            <span className={glass ? 'glass-pill text-[11px] text-[var(--glass-text-muted)]' : 'text-[10px] text-[var(--term-text-dim)]'}>
              {enabled ? 'DSP enabled' : 'Bypassed'} · Active profile:{' '}
              {preset === 'custom'
                ? 'Custom'
                : EQUALIZER_PRESETS.find((item) => item.id === preset)?.name ?? 'Flat'}
            </span>
          </div>

          <div className="flex flex-wrap items-end gap-3 border-y border-[var(--term-border)] py-3">
            <label className="min-w-52 flex-1 space-y-1">
              <span className="block text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]">
                Equalizer preset
              </span>
              <select
                value={preset}
                onChange={(event) => {
                  const selected = EQUALIZER_PRESETS.find(
                    (item) => item.id === event.currentTarget.value
                  );
                  if (selected) setPreset(selected.id);
                }}
                className={`h-9 w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 text-xs text-[var(--term-text-bright)] ${glass ? 'glass-select h-10 rounded-full px-4 text-[13px]' : ''}`}
                aria-label="Equalizer preset"
              >
                {EQUALIZER_PRESETS.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
                {preset === 'custom' && (
                  <option value="custom" disabled>
                    Custom
                  </option>
                )}
              </select>
            </label>
            <button
              type="button"
              onClick={reset}
              className={glass ? 'glass-pill-btn h-10' : 'h-9 border border-[var(--term-border)] px-3 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
            >
              {glass ? (
                <>
                  <RotateCcw className="h-3.5 w-3.5" /> Reset to Flat
                </>
              ) : (
                '[ RESET TO FLAT ]'
              )}
            </button>
          </div>

          <p className="text-[10px] leading-relaxed text-[var(--term-text-muted)]">
            Presets immediately update the native 10-band DSP. Moving any band
            switches the active profile to Custom.
          </p>

          <div className="grid grid-cols-1 gap-x-5 gap-y-3 sm:grid-cols-2">
            {EQUALIZER_BANDS.map((band, index) => {
              const gain = gains[index] ?? 0;
              return (
                <label
                  key={band.frequency}
                  className="grid grid-cols-[4.5rem_1fr_4.5rem] items-center gap-2 text-[11px]"
                >
                  <span className="text-[var(--term-text-muted)]">
                    {band.label}
                  </span>
                  <input
                    type="range"
                    min={EQUALIZER_MIN_GAIN_DB}
                    max={EQUALIZER_MAX_GAIN_DB}
                    step={0.5}
                    value={gain}
                    onChange={(event) =>
                      setGain(index, Number(event.currentTarget.value))
                    }
                    aria-label={`${band.label} gain`}
                    className={`w-full ${glass ? 'glass-range' : 'accent-[var(--term-border-bright)]'}`}
                  />
                  <output className="text-right tabular-nums text-[var(--term-text-bright)]">
                    {gain > 0 ? '+' : ''}
                    {gain.toFixed(1)} dB
                  </output>
                </label>
              );
            })}
          </div>
        </div>
      </section>
    </div>
  );
}
