'use client';

import { Check, Sparkles } from 'lucide-react';
import { useSettingsStore } from '@/store/useSettingsStore';
import { isDarkColor, mixHex, readableTextColor, type UiMode } from '@/lib/themes';
import { cn } from '@/lib/utils';

interface UiModePreviewProps {
  mode: UiMode;
  background: string;
  accent: string;
}

/**
 * Tiny pure HTML/CSS structural preview (sidebar, header, rows, dock).
 * No images, canvas or cloned app trees - just a few styled divs.
 */
export function UiModePreview({ mode, background, accent }: UiModePreviewProps) {
  const dark = isDarkColor(background);
  const text = dark ? '#f4f7fb' : '#111827';
  const panel = dark
    ? mixHex(background, '#ffffff', 0.1)
    : mixHex(background, '#ffffff', 0.78);
  const muted = mixHex(text, panel, 0.45);
  const border = dark ? 'rgba(255,255,255,0.22)' : 'rgba(15,23,42,0.16)';
  const accentText = readableTextColor(accent);
  const glass = mode === 'glass';

  return (
    <div
      className={cn('ui-preview', glass ? 'ui-preview-glass' : 'ui-preview-terminal')}
      style={{
        backgroundColor: background,
        color: text,
        fontFamily: glass ? 'var(--font-sans)' : 'var(--font-terminal)',
      }}
      aria-hidden
    >
      <div className="ui-preview-titlebar" style={{ borderColor: border }}>
        <span style={{ color: accent }}>aurora</span>
        <span style={{ color: muted }}>/ home</span>
      </div>
      <div className="ui-preview-body">
        <div
          className="ui-preview-sidebar"
          style={{ backgroundColor: panel, borderColor: border }}
        >
          <span className="ui-preview-brand" style={{ backgroundColor: accent }} />
          <span className="ui-preview-nav" style={{ backgroundColor: accent, color: accentText }} />
          <span className="ui-preview-nav" style={{ backgroundColor: muted, opacity: 0.35 }} />
          <span className="ui-preview-nav" style={{ backgroundColor: muted, opacity: 0.35 }} />
        </div>
        <div className="ui-preview-main">
          <div
            className="ui-preview-hero"
            style={{
              backgroundColor: glass ? panel : 'transparent',
              borderColor: border,
              backgroundImage: glass
                ? `radial-gradient(circle at 80% 40%, ${accent}55, transparent 60%)`
                : undefined,
            }}
          >
            <span style={{ color: text }} />
            <span style={{ color: muted }} />
          </div>
          <div className="ui-preview-cards">
            {[0, 1, 2].map((i) => (
              <div
                key={i}
                className="ui-preview-card"
                style={{ backgroundColor: panel, borderColor: border }}
              >
                <span style={{ backgroundColor: accent, opacity: i === 0 ? 1 : 0.55 }} />
                <span style={{ backgroundColor: muted, opacity: 0.5 }} />
              </div>
            ))}
          </div>
          <div className="ui-preview-rows">
            {[0, 1].map((i) => (
              <div
                key={i}
                className="ui-preview-row"
                style={{
                  backgroundColor: i === 0 ? `${accent}22` : panel,
                  borderColor: i === 0 ? accent : border,
                }}
              >
                <span style={{ backgroundColor: muted, opacity: 0.55 }} />
                <span style={{ backgroundColor: text, opacity: 0.7 }} />
              </div>
            ))}
          </div>
          <div
            className="ui-preview-dock"
            style={{
              backgroundColor: panel,
              borderColor: glass ? border : border,
            }}
          >
            <span style={{ backgroundColor: accent, borderRadius: '50%' }} />
            <span style={{ backgroundColor: muted, opacity: 0.5 }} />
            <span style={{ backgroundColor: accent, opacity: 0.8 }} />
          </div>
        </div>
      </div>
    </div>
  );
}

export function UiModeSelector() {
  const uiMode = useSettingsStore((s) => s.uiMode);
  const setUiMode = useSettingsStore((s) => s.setUiMode);
  const glassEffects = useSettingsStore((s) => s.glassEffects);
  const setGlassEffects = useSettingsStore((s) => s.setGlassEffects);
  const customization = useSettingsStore((s) => s.playerCustomization);

  const modes: Array<{
    id: UiMode;
    title: string;
    badge: string;
    description: string;
  }> = [
    {
      id: 'glass',
      title: 'Liquid Glass',
      badge: 'Default · v1.6.0',
      description:
        'Translucent layered panes, soft aurora ambient glow, rounded geometry and a floating player dock.',
    },
    {
      id: 'terminal',
      title: 'Audio Terminal (Classic)',
      badge: 'Classic',
      description:
        'The original high-contrast monospace terminal interface, preserved intact.',
    },
  ];

  return (
    <div className="space-y-3">
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {modes.map((mode) => {
          const selected = uiMode === mode.id;
          return (
            <button
              key={mode.id}
              type="button"
              onClick={() => setUiMode(mode.id)}
              aria-pressed={selected}
              className={cn(
                'ui-mode-card space-y-2 p-3 text-left',
                selected ? 'ui-mode-card-active' : ''
              )}
            >
              <UiModePreview
                mode={mode.id}
                background={customization.background}
                accent={customization.accentColor}
              />
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-semibold">
                  {mode.title}
                </span>
                <span className="ui-mode-badge inline-flex items-center gap-1 text-[10px]">
                  {selected ? (
                    <Check className="h-3 w-3" />
                  ) : mode.id === 'glass' ? (
                    <Sparkles className="h-3 w-3" />
                  ) : null}
                  {selected ? 'Active' : mode.badge}
                </span>
              </div>
              <p className="text-[11px] leading-relaxed opacity-75">
                {mode.description}
              </p>
            </button>
          );
        })}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--term-border)] pt-3">
        <div>
          <p className="text-xs font-semibold">Glass Effects</p>
          <p className="text-[11px] opacity-70">
            Frosted blur on floating surfaces. Disable for reduced transparency or lower GPU usage.
          </p>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={glassEffects}
          onClick={() => setGlassEffects(!glassEffects)}
          className={cn('ui-toggle', glassEffects ? 'ui-toggle-on' : '')}
        >
          <span className="ui-toggle-thumb" />
          <span className="sr-only">Toggle glass effects</span>
        </button>
      </div>
    </div>
  );
}
