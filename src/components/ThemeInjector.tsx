// AURORA_PATCH: runtime theme + custom CSS injector v1
'use client';

import { useEffect } from 'react';
import { useSettingsStore } from '@/store/useSettingsStore';
import {
  hexToRgb,
  isDarkColor,
  mixHex,
  normalizeUiMode,
  readableTextColor,
} from '@/lib/themes';

function rgba(hex: string, alpha: number): string {
  const rgb = hexToRgb(hex);
  if (!rgb) return hex;
  return `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${alpha})`;
}

const CUSTOM_CSS_ID = 'aurora-custom-css';

function cssVar(name: string, value: string): [string, string] {
  return [`--${name}`, value];
}

export function ThemeInjector() {
  const theme = useSettingsStore((state) => state.theme);
  const customization = useSettingsStore((state) => state.playerCustomization);
  const customCss = useSettingsStore((state) => state.customCss);
  const uiMode = useSettingsStore((state) => state.uiMode);
  const glassEffects = useSettingsStore((state) => state.glassEffects);

  useEffect(() => {
    const root = document.documentElement;
    const background = customization.background;
    const accent = customization.accentColor;
    const dark = isDarkColor(background);
    const text = dark ? '#f1f5f9' : '#111827';
    const accentText = readableTextColor(accent);
    const panel = mixHex(background, text, 0.065);
    const input = dark
      ? mixHex(background, '#000000', 0.34)
      : mixHex(background, '#ffffff', 0.62);
    const hover = mixHex(background, accent, 0.13);
    const border = mixHex(background, accent, 0.24);

    const auroraA = mixHex(accent, dark ? '#7c3aed' : '#0ea5e9', 0.55);
    const auroraB = mixHex(accent, dark ? '#22d3ee' : '#f59e0b', 0.4);
    const textBright = dark ? '#ffffff' : '#000000';
    const glassBase = dark
      ? mixHex(background, '#ffffff', 0.08)
      : mixHex(background, '#ffffff', 0.72);
    const glassElevated = dark
      ? mixHex(background, '#ffffff', 0.13)
      : mixHex(background, '#ffffff', 0.88);
    const glassInput = dark
      ? mixHex(background, '#000000', 0.18)
      : mixHex(background, '#ffffff', 0.55);
    const glassBorder = dark
      ? rgba('#ffffff', 0.14)
      : rgba('#0f172a', 0.12);
    const glassBorderStrong = dark
      ? rgba('#ffffff', 0.26)
      : rgba('#0f172a', 0.2);
    const glassHighlight = dark
      ? rgba('#ffffff', 0.22)
      : rgba('#ffffff', 0.7);
    const glassText = dark ? '#f4f7fb' : '#111827';
    const glassMuted = dark
      ? mixHex(glassText, glassBase, 0.32)
      : mixHex(glassText, glassBase, 0.38);

    root.setAttribute('data-theme', theme);
    root.setAttribute('data-ui-mode', normalizeUiMode(uiMode));
    root.setAttribute('data-glass-effects', glassEffects ? 'on' : 'off');
    root.style.colorScheme = dark ? 'dark' : 'light';

    const variables: Array<[string, string]> = [
      cssVar('term-bg', background),
      cssVar('term-bg-panel', panel),
      cssVar('term-bg-input', input),
      cssVar('term-bg-hover', hover),
      cssVar('term-border', border),
      cssVar('term-border-bright', accent),
      cssVar('term-text', text),
      cssVar('term-text-bright', dark ? '#ffffff' : '#000000'),
      cssVar('term-text-muted', mixHex(text, background, 0.34)),
      cssVar('term-text-dim', mixHex(text, background, 0.52)),
      cssVar('term-invert-bg', accent),
      cssVar('term-invert-text', accentText),
      cssVar('term-accent', accent),
      cssVar('term-tag-bg', mixHex(background, accent, 0.14)),
      cssVar('term-selection-bg', accent),
      cssVar('term-selection-text', accentText),
      cssVar('glass-surface', rgba(glassBase, dark ? 0.58 : 0.62)),
      cssVar('glass-surface-strong', rgba(glassElevated, dark ? 0.72 : 0.78)),
      cssVar('glass-surface-solid', glassElevated),
      cssVar('glass-input', rgba(glassInput, dark ? 0.55 : 0.5)),
      cssVar('glass-row', rgba(glassBase, dark ? 0.36 : 0.4)),
      cssVar('glass-row-hover', rgba(glassElevated, dark ? 0.52 : 0.6)),
      cssVar('glass-border', glassBorder),
      cssVar('glass-border-strong', glassBorderStrong),
      cssVar('glass-highlight', glassHighlight),
      cssVar('glass-shadow', dark ? 'rgba(0, 0, 0, 0.45)' : 'rgba(15, 23, 42, 0.14)'),
      cssVar('glass-text', glassText),
      cssVar('glass-text-muted', glassMuted),
      cssVar('glass-accent', accent),
      cssVar('glass-accent-soft', rgba(accent, dark ? 0.2 : 0.16)),
      cssVar('glass-accent-glow', rgba(accent, dark ? 0.38 : 0.28)),
      cssVar('glass-accent-contrast', accentText),
      cssVar('glass-aurora-1', rgba(accent, dark ? 0.28 : 0.22)),
      cssVar('glass-aurora-2', rgba(auroraA, dark ? 0.22 : 0.16)),
      cssVar('glass-aurora-3', rgba(auroraB, dark ? 0.14 : 0.1)),
      cssVar('glass-scrim', dark ? 'rgba(3, 7, 18, 0.68)' : 'rgba(15, 23, 42, 0.32)'),
      cssVar('glass-modal', rgba(glassElevated, dark ? 0.94 : 0.96)),
      cssVar('glass-modal-border', dark ? rgba('#ffffff', 0.18) : rgba('#0f172a', 0.14)),
    ];

    for (const [name, value] of variables) {
      root.style.setProperty(name, value);
    }

    root.style.fontSize = `${customization.fontSize}px`;
  }, [theme, customization, uiMode, glassEffects]);

  useEffect(() => {
    if (glassEffects) return;
    const root = document.documentElement;
    root.setAttribute('data-glass-effects', 'off');
  }, [glassEffects]);

  useEffect(() => {
    let style = document.getElementById(CUSTOM_CSS_ID) as HTMLStyleElement | null;
    if (!style) {
      style = document.createElement('style');
      style.id = CUSTOM_CSS_ID;
      style.setAttribute('data-aurora-custom-css', 'true');
      document.head.appendChild(style);
    }

    style.textContent = customCss;
  }, [customCss]);

  return null;
}
