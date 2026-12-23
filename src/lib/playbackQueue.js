/**
 * Playback queue construction and navigation. Kept separate from the store so
 * ordering rules can be exercised without a Tauri/React runtime.
 */
import { getPlaylistEntries } from './playlistEntries.js';

/**
 * @param {import('@/types').Track | null | undefined} track
 * @returns {boolean}
 */
export function isPlayableTrack(track) {
  return (
    !!track &&
    track.source !== 'imported' &&
    Boolean(track.url || track.filePath)
  );
}

/**
 * The library queue is only used when playback did not start from a playlist.
 *
 * @param {import('@/types').Track[]} tracks
 * @returns {{entryId: string, trackId: string}[]}
 */
export function buildLibraryQueue(tracks) {
  return tracks.filter(isPlayableTrack).map((track) => ({
    entryId: `library:${track.id}`,
    trackId: track.id,
  }));
}

/**
 * Builds the queue strictly from the playlist's ordered entries. Duplicate
 * track ids produce distinct queue entries, and entries whose track is
 * missing or still only imported metadata are skipped.
 *
 * @param {import('@/types').Playlist} playlist
 * @param {import('@/types').Track[]} tracks
 * @returns {{entryId: string, trackId: string, playlistId: string}[]}
 */
export function buildPlaylistQueue(playlist, tracks) {
  const byId = new Map(tracks.map((track) => [track.id, track]));
  return getPlaylistEntries(playlist)
    .filter((entry) => isPlayableTrack(byId.get(entry.trackId)))
    .map((entry) => ({
      entryId: entry.entryId,
      trackId: entry.trackId,
      playlistId: playlist.id,
    }));
}

/**
 * @param {import('@/types').Track[]} tracks
 * @param {{trackId: string} | undefined} entry
 * @returns {import('@/types').Track | null}
 */
export function trackForQueueEntry(tracks, entry) {
  if (!entry) return null;
  return tracks.find((track) => track.id === entry.trackId) ?? null;
}

/**
 * Moves one step through the current playback order (which is either the
 * playlist order or a stable shuffled order). Returns `null` when the queue is
 * empty or contains no playable track.
 *
 * @param {{entryId: string, trackId: string}[]} order
 * @param {string | null} currentEntryId
 * @param {string | null} currentTrackId
 * @param {1 | -1} direction
 * @param {import('@/types').Track[]} tracks
 * @returns {{entry: {entryId: string, trackId: string}, track: import('@/types').Track} | null}
 */
export function stepPlaybackQueue(
  order,
  currentEntryId,
  currentTrackId,
  direction,
  tracks
) {
  if (order.length === 0) return null;

  let index = order.findIndex((entry) => entry.entryId === currentEntryId);
  if (index < 0 && currentTrackId) {
    index = order.findIndex((entry) => entry.trackId === currentTrackId);
  }
  if (index < 0 && direction < 0) index = 0;

  for (let offset = 1; offset <= order.length; offset += 1) {
    const candidateIndex =
      direction > 0
        ? (index + offset) % order.length
        : (index - offset + order.length) % order.length;
    const entry = order[candidateIndex];
    const track = trackForQueueEntry(tracks, entry);
    if (track && isPlayableTrack(track)) {
      return { entry, track };
    }
  }
  return null;
}
