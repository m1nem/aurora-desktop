export const EQUALIZER_BANDS = [
  { label: '31 Hz', frequency: 31.25 },
  { label: '62 Hz', frequency: 62.5 },
  { label: '125 Hz', frequency: 125 },
  { label: '250 Hz', frequency: 250 },
  { label: '500 Hz', frequency: 500 },
  { label: '1 kHz', frequency: 1000 },
  { label: '2 kHz', frequency: 2000 },
  { label: '4 kHz', frequency: 4000 },
  { label: '8 kHz', frequency: 8000 },
  { label: '16 kHz', frequency: 16000 },
] as const;

export const EQUALIZER_MIN_GAIN_DB = -12;
export const EQUALIZER_MAX_GAIN_DB = 12;
export const FLAT_EQUALIZER_GAINS = EQUALIZER_BANDS.map(() => 0);

export type EqualizerGains = number[];
export const CUSTOM_EQUALIZER_PRESET = 'custom' as const;

export const EQUALIZER_PRESETS = [
  { id: 'flat', name: 'Flat', gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  { id: 'bass-boost', name: 'Bass Boost', gains: [4, 3.5, 2.5, 1, 0, 0, 0, 0, 0, 0] },
  { id: 'deep-bass', name: 'Deep Bass', gains: [5, 4.5, 3, 1, 0, 0, 0, 0, 0, 0] },
  { id: 'electronic', name: 'Electronic', gains: [3, 2, 0, -1, 0, 1, 2, 2, 1.5, 1] },
  { id: 'hip-hop', name: 'Hip-Hop', gains: [4, 3.5, 2, 0, -0.5, 0, 1, 1.5, 1, 0.5] },
  { id: 'rock', name: 'Rock', gains: [3, 2, 0, -1, 0, 1, 2, 3, 2, 1] },
  { id: 'metal', name: 'Metal', gains: [2, 1, 0, 1, -1, 1, 2.5, 3, 2, 1] },
  { id: 'pop', name: 'Pop', gains: [1.5, 2, 1, 0, -0.5, 0, 1, 1.5, 2, 1.5] },
  { id: 'vocal-clarity', name: 'Vocal Clarity', gains: [-1, -0.5, 0, 1, 1.5, 2, 2.5, 2, 1, 0] },
  { id: 'acoustic', name: 'Acoustic', gains: [2, 1, 0, -1, 0, 1, 2, 2, 1, 0.5] },
  { id: 'classical', name: 'Classical', gains: [2, 1, 0, 0, 0, 0, 0.5, 1, 2, 2] },
  { id: 'jazz', name: 'Jazz', gains: [2, 1, 0, 1, -1, -0.5, 0, 1, 2, 2] },
  { id: 'podcast', name: 'Podcast', gains: [-2, -1, 0, 1, 2, 2.5, 2, 1, 0, -1] },
  { id: 'night-listening', name: 'Night Listening', gains: [2, 1, 0, 0.5, 1, 1, 0.5, 0, -1, -2] },
] as const;

export type EqualizerPresetId =
  | (typeof EQUALIZER_PRESETS)[number]['id']
  | typeof CUSTOM_EQUALIZER_PRESET;

export function isEqualizerPresetId(value: unknown): value is EqualizerPresetId {
  return value === CUSTOM_EQUALIZER_PRESET ||
    (typeof value === 'string' &&
      EQUALIZER_PRESETS.some((preset) => preset.id === value));
}

export function inferEqualizerPreset(gains: number[]): EqualizerPresetId {
  const normalized = normalizeEqualizerGains(gains);
  const preset = EQUALIZER_PRESETS.find((candidate) =>
    candidate.gains.every((gain, index) => gain === normalized[index])
  );
  return preset?.id ?? CUSTOM_EQUALIZER_PRESET;
}

export function normalizeEqualizerGains(value: unknown): number[] {
  const gains = Array.isArray(value) ? value : [];
  return EQUALIZER_BANDS.map((_, index) => {
    const gain = gains[index];
    return typeof gain === 'number' && Number.isFinite(gain)
      ? Math.max(EQUALIZER_MIN_GAIN_DB, Math.min(EQUALIZER_MAX_GAIN_DB, gain))
      : 0;
  });
}
