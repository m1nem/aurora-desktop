/**
 * @param {unknown} value
 * @returns {'original' | 'romanized'}
 */
export function lyricsDisplayModeFromPersistence(value) {
  return value === 'romanized' ? 'romanized' : 'original';
}
