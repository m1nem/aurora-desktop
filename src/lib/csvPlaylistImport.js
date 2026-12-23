/**
 * Pure helpers used by the Exportify CSV import flow.
 */

/**
 * @param {string} fileName
 * @returns {string}
 */
export function playlistNameFromFile(fileName) {
  const name = fileName
    .replace(/\.csv$/i, '')
    .replace(/[_-]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  return name || 'Imported Playlist';
}

/**
 * Unicode-friendly loose comparison text (diacritics stripped, punctuation
 * removed). Non-Latin scripts are kept intact.
 *
 * @param {string} value
 * @returns {string}
 */
export function normalizeMatchText(value) {
  return String(value ?? '')
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .replace(/\s+/g, ' ');
}

/**
 * @param {string} left
 * @param {string} right
 * @returns {boolean}
 */
function artistNamesCompatible(left, right) {
  const a = normalizeMatchText(left);
  const b = normalizeMatchText(right);
  if (!a || !b) return false;
  if (a === b || a.includes(b) || b.includes(a)) return true;

  const leftTokens = new Set(a.split(' '));
  const rightTokens = new Set(b.split(' '));
  let shared = 0;
  for (const token of leftTokens) {
    if (rightTokens.has(token)) shared += 1;
  }
  const smaller = Math.min(leftTokens.size, rightTokens.size);
  return smaller > 0 && shared / smaller >= 0.6;
}

/**
 * Finds an already-downloaded library track that can safely satisfy a CSV row
 * without downloading the same song again. The YouTube id must match, or the
 * title, artist and duration must all be compatible. Imported metadata
 * placeholders are never treated as playable audio.
 *
 * @param {import('@/types').Track[]} tracks
 * @param {{ id?: string, title: string, author: string, duration?: number }} candidate
 * @returns {import('@/types').Track | null}
 */
export function findReusableLibraryTrack(tracks, candidate) {
  const playable = (track) =>
    !!track &&
    track.source !== 'imported' &&
    Boolean(track.url || track.filePath);

  const byId = candidate.id
    ? tracks.find((track) => track.id === candidate.id && playable(track))
    : undefined;
  if (byId) return byId;

  const title = normalizeMatchText(candidate.title);
  if (!title) return null;
  return (
    tracks.find((track) => {
      if (!playable(track)) return false;
      if (normalizeMatchText(track.title) !== title) return false;
      if (!artistNamesCompatible(track.author, candidate.author)) return false;
      const expected = Number(candidate.duration) || 0;
      const actual = Number(track.duration) || 0;
      if (expected > 0 && actual > 0 && Math.abs(expected - actual) > 5) {
        return false;
      }
      return true;
    }) ?? null
  );
}
