/**
 * Playlist entry helpers.
 *
 * A playlist owns ordered entries. Each entry has its own stable id so a
 * playlist can contain the same library track more than once and so removal,
 * reordering and the playback queue never confuse a track id with its position
 * in a playlist.
 */

function fnv1aHex(value) {
  let hash = 0x811c9dc5;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index) & 0xff;
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, '0');
}

/**
 * Mirrors the Rust migration function so two devices that have never
 * normalized the same legacy playlist generate identical entry ids.
 *
 * @param {string} playlistId
 * @param {number} index
 * @param {string} trackId
 * @param {number} [salt]
 * @returns {string}
 */
export function stablePlaylistEntryId(
  playlistId,
  index,
  trackId,
  salt = 0
) {
  const seed = `${playlistId}\u001f${index}\u001f${salt}\u001f${trackId}`;
  return `e${fnv1aHex(seed)}-${index}`;
}

/** @returns {string} */
export function createPlaylistEntryId() {
  if (
    typeof crypto !== 'undefined' &&
    typeof crypto.randomUUID === 'function'
  ) {
    return `e-${crypto.randomUUID()}`;
  }
  return `e-${Math.random().toString(36).slice(2, 12)}${Date.now().toString(36)}`;
}

/**
 * @typedef {import('@/types').Playlist} Playlist
 */

/**
 * Ensures `entryIds` is exactly parallel to `trackIds`, keeping existing ids
 * stable and filling only legacy/missing positions.
 *
 * @param {Playlist} playlist
 * @returns {Playlist}
 */
export function normalizePlaylistEntries(playlist) {
  const trackIds = Array.isArray(playlist.trackIds)
    ? playlist.trackIds.filter((value) => typeof value === 'string')
    : [];
  const existing = Array.isArray(playlist.entryIds) ? playlist.entryIds : [];
  const seen = new Set();
  /** @type {string[]} */
  const entryIds = [];

  for (let index = 0; index < trackIds.length; index += 1) {
    let candidate =
      typeof existing[index] === 'string'
        ? existing[index].trim().slice(0, 128)
        : '';
    if (!candidate || seen.has(candidate)) {
      let salt = 0;
      do {
        candidate = stablePlaylistEntryId(
          playlist.id ?? '',
          index,
          trackIds[index],
          salt
        );
        salt += 1;
      } while (seen.has(candidate));
    }
    seen.add(candidate);
    entryIds.push(candidate);
  }

  return { ...playlist, trackIds, entryIds };
}

/**
 * @param {Playlist[]} playlists
 * @returns {Playlist[]}
 */
export function normalizePlaylists(playlists) {
  return playlists.map((playlist) => normalizePlaylistEntries(playlist));
}

/**
 * @param {Playlist} playlist
 * @returns {{entryId: string, trackId: string}[]}
 */
export function getPlaylistEntries(playlist) {
  const normalized = normalizePlaylistEntries(playlist);
  return normalized.trackIds.map((trackId, index) => ({
    entryId: normalized.entryIds[index],
    trackId,
  }));
}

/**
 * Appends a new entry. Duplicate track ids are allowed; each gets a new entry
 * id. Pass `entryId` when the caller already owns a stable id (CSV import).
 *
 * @param {Playlist} playlist
 * @param {string} trackId
 * @param {string} [entryId]
 * @returns {Playlist}
 */
export function appendPlaylistEntry(playlist, trackId, entryId) {
  const normalized = normalizePlaylistEntries(playlist);
  return {
    ...normalized,
    trackIds: [...normalized.trackIds, trackId],
    entryIds: [...normalized.entryIds, entryId || createPlaylistEntryId()],
  };
}

/**
 * @param {Playlist} playlist
 * @param {string} entryId
 * @returns {Playlist}
 */
export function removePlaylistEntry(playlist, entryId) {
  const normalized = normalizePlaylistEntries(playlist);
  const index = normalized.entryIds.indexOf(entryId);
  if (index === -1) return playlist;
  return {
    ...normalized,
    trackIds: normalized.trackIds.filter((_, current) => current !== index),
    entryIds: normalized.entryIds.filter((_, current) => current !== index),
  };
}

/**
 * Moves an entry while leaving all other entry ids stable.
 *
 * @param {Playlist} playlist
 * @param {number} fromIndex
 * @param {number} toIndex
 * @returns {Playlist}
 */
export function movePlaylistEntry(playlist, fromIndex, toIndex) {
  const normalized = normalizePlaylistEntries(playlist);
  const last = normalized.trackIds.length - 1;
  if (
    last < 0 ||
    !Number.isInteger(fromIndex) ||
    !Number.isInteger(toIndex) ||
    fromIndex < 0 ||
    toIndex < 0 ||
    fromIndex > last ||
    toIndex > last ||
    fromIndex === toIndex
  ) {
    return playlist;
  }

  const trackIds = [...normalized.trackIds];
  const entryIds = [...normalized.entryIds];
  const [trackId] = trackIds.splice(fromIndex, 1);
  const [entryId] = entryIds.splice(fromIndex, 1);
  trackIds.splice(toIndex, 0, trackId);
  entryIds.splice(toIndex, 0, entryId);
  return { ...normalized, trackIds, entryIds };
}

/**
 * Merges two versions of one playlist by entry id, keeping the current order
 * first and appending entries this device has not seen yet.
 *
 * @param {Playlist} current
 * @param {Playlist} incoming
 * @returns {Playlist}
 */
export function mergePlaylistEntries(current, incoming) {
  const base = normalizePlaylistEntries(current);
  const remote = normalizePlaylistEntries(incoming);
  const seen = new Set(base.entryIds);
  const trackIds = [...base.trackIds];
  const entryIds = [...base.entryIds];

  remote.entryIds.forEach((entryId, index) => {
    if (seen.has(entryId)) return;
    seen.add(entryId);
    entryIds.push(entryId);
    trackIds.push(remote.trackIds[index]);
  });

  return { ...base, ...remote, trackIds, entryIds };
}

/**
 * Builds playback order. When shuffle is enabled the currently playing entry
 * stays first and the rest are shuffled. Disabling shuffle simply returns the
 * playlist order supplied by the caller.
 *
 * @template {{ entryId: string }} T
 * @param {T[]} queue
 * @param {string | null} currentEntryId
 * @param {boolean} shuffle
 * @param {() => number} [random]
 * @returns {T[]}
 */
export function buildPlayOrder(queue, currentEntryId, shuffle, random = Math.random) {
  if (!shuffle) return queue.slice();
  const current = currentEntryId
    ? queue.find((entry) => entry.entryId === currentEntryId)
    : undefined;
  const rest = queue.filter((entry) => entry.entryId !== currentEntryId);
  for (let index = rest.length - 1; index > 0; index -= 1) {
    const swap = Math.floor(random() * (index + 1));
    [rest[index], rest[swap]] = [rest[swap], rest[index]];
  }
  return current ? [current, ...rest] : rest;
}

/**
 * Filters an existing shuffle order down to entries that still exist, then
 * appends newly added entries. Existing random order is preserved.
 *
 * @template {{ entryId: string }} T
 * @param {T[]} order
 * @param {T[]} queue
 * @returns {T[]}
 */
export function reconcilePlayOrder(order, queue) {
  const remaining = new Map(queue.map((entry) => [entry.entryId, entry]));
  /** @type {T[]} */
  const next = [];
  const seen = new Set();
  for (const entry of order) {
    const current = remaining.get(entry.entryId);
    if (current && !seen.has(entry.entryId)) {
      next.push(current);
      seen.add(entry.entryId);
    }
  }
  for (const entry of queue) {
    if (!seen.has(entry.entryId)) {
      next.push(entry);
      seen.add(entry.entryId);
    }
  }
  return next;
}
