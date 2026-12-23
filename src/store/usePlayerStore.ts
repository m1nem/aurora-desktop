// AURORA_PATCH: player store v3 - playlist entry identity + playlist-aware queue
import { create } from 'zustand';
import {
  persist,
  type PersistStorage,
  type StorageValue,
} from 'zustand/middleware';
import { isUsableDuration } from '@/lib/audioDuration';
import {
  appendPlaylistEntry,
  buildPlayOrder,
  createPlaylistEntryId,
  mergePlaylistEntries,
  movePlaylistEntry,
  normalizePlaylistEntries,
  normalizePlaylists,
  reconcilePlayOrder,
  removePlaylistEntry,
} from '@/lib/playlistEntries';
import {
  buildLibraryQueue,
  buildPlaylistQueue,
  stepPlaybackQueue,
  trackForQueueEntry,
} from '@/lib/playbackQueue';
import type {
  PlaybackQueueEntry,
  Playlist,
  RepeatMode,
  Track,
} from '@/types';

interface PlayerState {
  tracks: Track[];
  playlists: Playlist[];
  currentTrack: Track | null;
  isPlaying: boolean;
  volume: number;
  progress: number;
  duration: number;
  shuffle: boolean;
  repeatMode: RepeatMode;
  /** Runtime counter incremented whenever a track is explicitly triggered. */
  playNonce: number;

  /**
   * Active playback queue. `queuePlaylistId` is set only while a playlist is
   * the active source; `queue` is always in that source's order and each entry
   * keeps the playlist entry id (or a synthetic `library:` id) so duplicate
   * tracks remain distinguishable.
   */
  queuePlaylistId: string | null;
  queue: PlaybackQueueEntry[];
  playOrder: PlaybackQueueEntry[];
  currentEntryId: string | null;

  /** Account that owns the persisted library. `null` means guest/local. */
  ownerId: string | null;
  /** Changes on every library mutation so sync can resolve conflicts. */
  libraryUpdatedAt: number;

  addTrack: (t: Track) => void;
  addTracks: (t: Track[]) => void;
  updateTrack: (id: string, patch: Partial<Track>) => void;
  removeTrack: (id: string) => void;
  setCurrentTrack: (t: Track | null) => void;
  play: () => void;
  pause: () => void;
  togglePlay: () => void;
  next: () => void;
  prev: () => void;
  setVolume: (v: number) => void;
  setProgress: (p: number) => void;
  setDuration: (d: number) => void;
  toggleShuffle: () => void;
  cycleRepeatMode: () => void;

  createPlaylist: (name: string) => string;
  deletePlaylist: (id: string) => void;
  renamePlaylist: (id: string, name: string) => void;
  addTrackToPlaylist: (playlistId: string, trackId: string) => string | null;
  removePlaylistEntry: (playlistId: string, entryId: string) => void;
  reorderPlaylistEntries: (
    playlistId: string,
    fromIndex: number,
    toIndex: number
  ) => void;
  playPlaylist: (playlistId: string, startEntryId?: string | null) => void;
  playPlaylistEntry: (playlistId: string, entryId: string) => void;
  clearLibrary: () => void;

  replaceLibrary: (
    tracks: Track[],
    playlists: Playlist[],
    ownerId?: string | null,
    updatedAt?: number
  ) => void;
  mergeLibrary: (
    tracks: Track[],
    playlists: Playlist[],
    ownerId?: string | null
  ) => void;
  setOwnerId: (ownerId: string | null) => void;
}

type PersistedPlayerState = Pick<
  PlayerState,
  | 'tracks'
  | 'playlists'
  | 'currentTrack'
  | 'volume'
  | 'shuffle'
  | 'repeatMode'
  | 'ownerId'
  | 'libraryUpdatedAt'
  | 'queuePlaylistId'
  | 'queue'
  | 'playOrder'
  | 'currentEntryId'
>;

const PERSISTED_PLAYER_KEYS: Array<keyof PersistedPlayerState> = [
  'tracks',
  'playlists',
  'currentTrack',
  'volume',
  'shuffle',
  'repeatMode',
  'ownerId',
  'libraryUpdatedAt',
  'queuePlaylistId',
  'queue',
  'playOrder',
  'currentEntryId',
];
const PLAYER_PERSIST_DEBOUNCE_MS = 300;

function samePersistedState(
  left: PersistedPlayerState,
  right: PersistedPlayerState
): boolean {
  return PERSISTED_PLAYER_KEYS.every((key) => Object.is(left[key], right[key]));
}

function stripRuntimeTrackFields(track: Track): Track {
  if (!('lyrics' in track) && !('syncedLyrics' in track)) return track;
  const { lyrics: _lyrics, syncedLyrics: _syncedLyrics, ...rest } =
    track as Track & { lyrics?: unknown; syncedLyrics?: unknown };
  return rest;
}

function sanitizePersistedTracks(tracks: Track[]): Track[] {
  let changed = false;
  const next = tracks.map((track) => {
    const clean = stripRuntimeTrackFields(track);
    if (clean !== track) changed = true;
    return clean;
  });
  return changed ? next : tracks;
}

function sanitizeTrackPatch(patch: Partial<Track>): Partial<Track> {
  if (!('lyrics' in patch) && !('syncedLyrics' in patch)) return patch;
  const { lyrics: _lyrics, syncedLyrics: _syncedLyrics, ...rest } = patch as
    Partial<Track> & { lyrics?: unknown; syncedLyrics?: unknown };
  return rest;
}

function revokeTrackBlobUrl(url: string | undefined): void {
  if (!url || !url.startsWith('blob:') || typeof URL === 'undefined') return;
  try {
    URL.revokeObjectURL(url);
  } catch {}
}

function createPlayerStorage(): PersistStorage<PersistedPlayerState> {
  const isBrowser = typeof window !== 'undefined';
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending: {
    name: string;
    value: StorageValue<PersistedPlayerState>;
  } | null = null;
  let lastSaved: PersistedPlayerState | null = null;
  let lastSavedName = '';

  const flush = () => {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    const next = pending;
    pending = null;
    if (!isBrowser || !next) return;
    if (
      lastSavedName === next.name &&
      lastSaved &&
      samePersistedState(lastSaved, next.value.state)
    ) {
      return;
    }
    try {
      window.localStorage.setItem(next.name, JSON.stringify(next.value));
      lastSaved = next.value.state;
      lastSavedName = next.name;
    } catch {}
  };

  if (isBrowser) {
    window.addEventListener('pagehide', flush);
    window.addEventListener('beforeunload', flush);
  }

  return {
    getItem: (name) => {
      if (!isBrowser) return null;
      try {
        const raw = window.localStorage.getItem(name);
        if (!raw) return null;
        const parsed = JSON.parse(raw) as StorageValue<PersistedPlayerState> | null;
        if (!parsed?.state) return null;

        const rawTracks = Array.isArray(parsed.state.tracks)
          ? parsed.state.tracks
          : [];
        const tracks = sanitizePersistedTracks(rawTracks);
        const currentTrack = parsed.state.currentTrack
          ? stripRuntimeTrackFields(parsed.state.currentTrack)
          : parsed.state.currentTrack;
        const cleanState = { ...parsed.state, tracks, currentTrack };
        lastSaved = cleanState;
        lastSavedName = name;

        if (tracks !== parsed.state.tracks || currentTrack !== parsed.state.currentTrack) {
          if (pending === null) {
            pending = { name, value: { ...parsed, state: cleanState } };
            timer = setTimeout(flush, PLAYER_PERSIST_DEBOUNCE_MS);
          }
          return { ...parsed, state: cleanState };
        }
        return parsed;
      } catch {
        return null;
      }
    },
    setItem: (name, value) => {
      if (!isBrowser) return;
      if (
        pending === null &&
        lastSavedName === name &&
        lastSaved &&
        samePersistedState(lastSaved, value.state)
      ) {
        return;
      }
      pending = { name, value };
      if (timer === null) {
        timer = setTimeout(flush, PLAYER_PERSIST_DEBOUNCE_MS);
      }
    },
    removeItem: (name) => {
      if (!isBrowser) return;
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      pending = null;
      lastSaved = null;
      lastSavedName = '';
      try {
        window.localStorage.removeItem(name);
      } catch {}
    },
  };
}

const playerStorage = createPlayerStorage();

const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36);

function entryTrack(
  tracks: Track[],
  entry: PlaybackQueueEntry | undefined
): Track | null {
  return trackForQueueEntry(tracks, entry);
}

function trackDuration(track: Track | null): number {
  return track && isUsableDuration(track.duration) ? track.duration : 0;
}

/**
 * Rebuilds the playback queue after a library or playlist mutation. Existing
 * playlist order is always authoritative when shuffle is off; when shuffle is
 * on the existing shuffled order is preserved and only pruned/extended.
 */
function reconcilePlayback(
  state: PlayerState,
  nextTracks: Track[],
  nextPlaylists: Playlist[],
  options: {
    isPlaying?: boolean;
    advanceIfMissing?: boolean;
  } = {}
): Partial<PlayerState> {
  const playlists = normalizePlaylists(nextPlaylists);
  let queuePlaylistId = state.queuePlaylistId;
  const activePlaylist = queuePlaylistId
    ? playlists.find((playlist) => playlist.id === queuePlaylistId) ?? null
    : null;
  if (!activePlaylist) queuePlaylistId = null;

  const queue = activePlaylist
    ? buildPlaylistQueue(activePlaylist, nextTracks)
    : buildLibraryQueue(nextTracks);

  let playOrder = state.shuffle
    ? reconcilePlayOrder(state.playOrder, queue)
    : queue.slice();
  if (state.shuffle && playOrder.length === 0 && queue.length > 0) {
    playOrder = buildPlayOrder(queue, state.currentEntryId, true);
  }

  let entry = state.currentEntryId
    ? queue.find((item) => item.entryId === state.currentEntryId)
    : undefined;
  if (!entry && state.currentTrack) {
    entry = queue.find((item) => item.trackId === state.currentTrack?.id);
  }

  if (!entry && options.advanceIfMissing && queue.length > 0) {
    const previousOrder = state.playOrder.length ? state.playOrder : state.queue;
    let previousIndex = previousOrder.findIndex(
      (item) => item.entryId === state.currentEntryId
    );
    if (previousIndex < 0 && state.currentTrack) {
      previousIndex = previousOrder.findIndex(
        (item) => item.trackId === state.currentTrack?.id
      );
    }
    const candidates = playOrder.length ? playOrder : queue;
    const start = previousIndex >= 0 ? Math.min(previousIndex, candidates.length - 1) : 0;
    for (let offset = 0; offset < candidates.length; offset += 1) {
      const candidate = candidates[(start + offset) % candidates.length];
      const found = queue.find((item) => item.entryId === candidate.entryId);
      if (found) {
        entry = found;
        break;
      }
    }
  }

  if (entry) {
    const track = entryTrack(nextTracks, entry);
    if (track) {
      if (!playOrder.some((item) => item.entryId === entry.entryId)) {
        playOrder = [...playOrder, entry];
      }
      const changed =
        state.currentEntryId !== entry.entryId ||
        state.currentTrack?.id !== track.id;
      return {
        tracks: nextTracks,
        playlists,
        queuePlaylistId,
        queue,
        playOrder,
        currentEntryId: entry.entryId,
        currentTrack: track,
        isPlaying: options.isPlaying ?? state.isPlaying,
        playNonce: changed ? state.playNonce + 1 : state.playNonce,
        progress: changed ? 0 : state.progress,
        duration: changed ? trackDuration(track) : state.duration,
      };
    }
  }

  return {
    tracks: nextTracks,
    playlists,
    queuePlaylistId,
    queue,
    playOrder,
    currentEntryId: null,
    currentTrack: null,
    isPlaying: false,
    progress: 0,
    duration: 0,
  };
}

function selectQueueEntry(
  state: PlayerState,
  queuePlaylistId: string | null,
  queue: PlaybackQueueEntry[],
  entry: PlaybackQueueEntry,
  shuffle = state.shuffle
): Partial<PlayerState> {
  const track = entryTrack(state.tracks, entry);
  if (!track) return {};
  const playOrder = buildPlayOrder(queue, entry.entryId, shuffle);
  return {
    queuePlaylistId,
    queue,
    playOrder,
    currentEntryId: entry.entryId,
    currentTrack: track,
    isPlaying: true,
    progress: 0,
    duration: trackDuration(track),
    playNonce: state.playNonce + 1,
  };
}

function stepQueue(state: PlayerState, direction: 1 | -1): Partial<PlayerState> {
  const order = state.playOrder.length ? state.playOrder : state.queue;
  const next = stepPlaybackQueue(
    order,
    state.currentEntryId,
    state.currentTrack?.id ?? null,
    direction,
    state.tracks
  );
  if (next) {
    return {
      currentEntryId: next.entry.entryId,
      currentTrack: next.track,
      isPlaying: true,
      progress: 0,
      duration: trackDuration(next.track),
      playNonce: state.playNonce + 1,
    };
  }
  return {
    currentTrack: null,
    currentEntryId: null,
    isPlaying: false,
    progress: 0,
    duration: 0,
  };
}

export const usePlayerStore = create<PlayerState>()(
  persist(
    (set) => ({
      tracks: [],
      playlists: [],
      currentTrack: null,
      isPlaying: false,
      volume: 0.8,
      progress: 0,
      duration: 0,
      shuffle: false,
      repeatMode: 'off',
      playNonce: 0,
      queuePlaylistId: null,
      queue: [],
      playOrder: [],
      currentEntryId: null,
      ownerId: null,
      libraryUpdatedAt: 0,

      addTrack: (t) =>
        set((s) => {
          const track = stripRuntimeTrackFields(t);
          if (s.tracks.some((x) => x.id === track.id)) return s;
          const tracks = [...s.tracks, track];
          return {
            ...reconcilePlayback(s, tracks, s.playlists),
            libraryUpdatedAt: Date.now(),
          };
        }),

      addTracks: (ts) =>
        set((s) => {
          const existing = new Set(s.tracks.map((x) => x.id));
          const filtered = ts
            .map(stripRuntimeTrackFields)
            .filter((t) => !existing.has(t.id));
          if (filtered.length === 0) return s;
          const tracks = [...s.tracks, ...filtered];
          return {
            ...reconcilePlayback(s, tracks, s.playlists),
            libraryUpdatedAt: Date.now(),
          };
        }),

      updateTrack: (id, patch) =>
        set((s) => {
          const index = s.tracks.findIndex((t) => t.id === id);
          if (index === -1) return s;
          const safePatch = sanitizeTrackPatch(patch);
          const tracks = s.tracks.slice();
          tracks[index] = { ...tracks[index], ...safePatch };
          return {
            tracks,
            currentTrack:
              s.currentTrack?.id === id
                ? { ...s.currentTrack, ...safePatch }
                : s.currentTrack,
            libraryUpdatedAt: Date.now(),
          };
        }),

      removeTrack: (id) =>
        set((s) => {
          const removed = s.tracks.find((track) => track.id === id);
          const tracks = s.tracks.filter((t) => t.id !== id);
          const playlists = s.playlists.map((playlist) => {
            const normalized = normalizePlaylistEntries(playlist);
            const keptTrackIds: string[] = [];
            const keptEntryIds: string[] = [];
            normalized.trackIds.forEach((trackId, index) => {
              if (trackId === id) return;
              keptTrackIds.push(trackId);
              keptEntryIds.push(normalized.entryIds[index]);
            });
            return {
              ...normalized,
              trackIds: keptTrackIds,
              entryIds: keptEntryIds,
            };
          });
          revokeTrackBlobUrl(removed?.url);
          return {
            ...reconcilePlayback(s, tracks, playlists, {
              advanceIfMissing: Boolean(s.queuePlaylistId),
            }),
            libraryUpdatedAt: Date.now(),
          };
        }),

      setCurrentTrack: (t) =>
        set((s) => {
          if (!t) {
            return {
              currentTrack: null,
              currentEntryId: null,
              isPlaying: false,
              progress: 0,
              duration: 0,
            };
          }
          if (t.source === 'imported') {
            return {
              currentTrack: t,
              currentEntryId: null,
              isPlaying: false,
              progress: 0,
              duration: trackDuration(t),
              playNonce: s.playNonce + 1,
            };
          }
          const queue = buildLibraryQueue(s.tracks);
          const entry =
            queue.find((item) => item.trackId === t.id) ?? {
              entryId: `library:${t.id}`,
              trackId: t.id,
            };
          const playOrder = buildPlayOrder(queue, entry.entryId, s.shuffle);
          return {
            queuePlaylistId: null,
            queue,
            playOrder,
            currentEntryId: entry.entryId,
            currentTrack: t,
            isPlaying: true,
            progress: 0,
            duration: trackDuration(t),
            playNonce: s.playNonce + 1,
          };
        }),

      play: () => set({ isPlaying: true }),
      pause: () => set({ isPlaying: false }),
      togglePlay: () => set((s) => ({ isPlaying: !s.isPlaying })),

      next: () => set((s) => stepQueue(s, 1)),
      prev: () => set((s) => stepQueue(s, -1)),

      setVolume: (v) =>
        set({ volume: Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0.8 }),
      setProgress: (p) =>
        set({ progress: Number.isFinite(p) && p >= 0 ? p : 0 }),
      setDuration: (d) =>
        set({ duration: isUsableDuration(d) ? d : 0 }),
      toggleShuffle: () =>
        set((s) => {
          const shuffle = !s.shuffle;
          return {
            shuffle,
            playOrder: buildPlayOrder(s.queue, s.currentEntryId, shuffle),
          };
        }),

      cycleRepeatMode: () =>
        set((s) => ({
          repeatMode:
            s.repeatMode === 'off' ? 'all' : s.repeatMode === 'all' ? 'one' : 'off',
        })),

      createPlaylist: (name) => {
        const id = uid();
        const playlist: Playlist = {
          id,
          name: name.trim() || 'Untitled playlist',
          trackIds: [],
          entryIds: [],
          createdAt: Date.now(),
        };
        set((s) => ({
          playlists: [...s.playlists, playlist],
          libraryUpdatedAt: Date.now(),
        }));
        return id;
      },

      deletePlaylist: (id) =>
        set((s) => {
          const playlists = s.playlists.filter((p) => p.id !== id);
          return {
            ...reconcilePlayback(s, s.tracks, playlists),
            libraryUpdatedAt: Date.now(),
          };
        }),

      renamePlaylist: (id, name) =>
        set((s) => ({
          playlists: s.playlists.map((p) =>
            p.id === id
              ? { ...normalizePlaylistEntries(p), name: name.trim() || p.name }
              : p
          ),
          libraryUpdatedAt: Date.now(),
        })),

      addTrackToPlaylist: (playlistId, trackId) => {
        let entryId: string | null = null;
        set((s) => {
          const playlist = s.playlists.find((p) => p.id === playlistId);
          if (!playlist) return s;
          entryId = createPlaylistEntryId();
          const updated = appendPlaylistEntry(playlist, trackId, entryId);
          const playlists = s.playlists.map((p) =>
            p.id === playlistId ? updated : p
          );
          return {
            ...reconcilePlayback(s, s.tracks, playlists),
            libraryUpdatedAt: Date.now(),
          };
        });
        return entryId;
      },

      removePlaylistEntry: (playlistId, entryId) =>
        set((s) => {
          const playlist = s.playlists.find((p) => p.id === playlistId);
          if (!playlist) return s;
          const updated = removePlaylistEntry(playlist, entryId);
          if (updated === playlist) return s;
          const playlists = s.playlists.map((p) =>
            p.id === playlistId ? updated : p
          );
          return {
            ...reconcilePlayback(s, s.tracks, playlists, {
              advanceIfMissing: true,
            }),
            libraryUpdatedAt: Date.now(),
          };
        }),

      reorderPlaylistEntries: (playlistId, fromIndex, toIndex) =>
        set((s) => {
          const playlist = s.playlists.find((p) => p.id === playlistId);
          if (!playlist) return s;
          const updated = movePlaylistEntry(playlist, fromIndex, toIndex);
          if (updated === playlist) return s;
          const playlists = s.playlists.map((p) =>
            p.id === playlistId ? updated : p
          );
          return {
            ...reconcilePlayback(s, s.tracks, playlists),
            libraryUpdatedAt: Date.now(),
          };
        }),

      playPlaylist: (playlistId, startEntryId) =>
        set((s) => {
          const playlist = s.playlists.find((p) => p.id === playlistId);
          if (!playlist) return s;
          const queue = buildPlaylistQueue(playlist, s.tracks);
          if (queue.length === 0) return s;
          const entry =
            (startEntryId
              ? queue.find((item) => item.entryId === startEntryId)
              : undefined) ?? queue[0];
          return selectQueueEntry(s, playlistId, queue, entry);
        }),

      playPlaylistEntry: (playlistId, entryId) =>
        set((s) => {
          const playlist = s.playlists.find((p) => p.id === playlistId);
          if (!playlist) return s;
          const queue = buildPlaylistQueue(playlist, s.tracks);
          const entry = queue.find((item) => item.entryId === entryId);
          if (!entry) return s;
          return selectQueueEntry(s, playlistId, queue, entry);
        }),

      clearLibrary: () =>
        set((s) => {
          for (const track of s.tracks) revokeTrackBlobUrl(track.url);
          return {
            tracks: [],
            playlists: [],
            currentTrack: null,
            isPlaying: false,
            queuePlaylistId: null,
            queue: [],
            playOrder: [],
            currentEntryId: null,
            progress: 0,
            duration: 0,
            libraryUpdatedAt: Date.now(),
          };
        }),

      replaceLibrary: (tracks, playlists, ownerId, updatedAt) =>
        set((s) => {
          const nextTracks = sanitizePersistedTracks(tracks);
          const nextUrls = new Set(nextTracks.map((track) => track.url));
          for (const track of s.tracks) {
            if (!nextUrls.has(track.url)) revokeTrackBlobUrl(track.url);
          }
          return {
            ...reconcilePlayback(s, nextTracks, playlists, {
              isPlaying: false,
              advanceIfMissing: Boolean(s.queuePlaylistId),
            }),
            ownerId: ownerId === undefined ? s.ownerId : ownerId,
            libraryUpdatedAt: updatedAt ?? Date.now(),
          };
        }),

      mergeLibrary: (tracks, playlists, ownerId) =>
        set((s) => {
          const trackMap = new Map(
            sanitizePersistedTracks(s.tracks).map((t) => [t.id, t])
          );
          for (const t of sanitizePersistedTracks(tracks)) trackMap.set(t.id, t);

          const playlistMap = new Map(
            s.playlists.map((p) => [p.id, normalizePlaylistEntries(p)])
          );
          for (const p of playlists) {
            const existing = playlistMap.get(p.id);
            playlistMap.set(
              p.id,
              existing
                ? mergePlaylistEntries(existing, p)
                : normalizePlaylistEntries(p)
            );
          }

          return {
            ...reconcilePlayback(
              s,
              Array.from(trackMap.values()),
              Array.from(playlistMap.values()),
              { advanceIfMissing: Boolean(s.queuePlaylistId) }
            ),
            ownerId: ownerId === undefined ? s.ownerId : ownerId,
            libraryUpdatedAt: Date.now(),
          };
        }),

      setOwnerId: (ownerId) => set({ ownerId }),
    }),
    {
      name: 'aurora-library-v1',
      storage: playerStorage,
      version: 3,
      migrate: (persisted) => persisted as PersistedPlayerState,
      // Rehydrate after mount (SessionSync does it) so the server-rendered HTML
      // and the first client render match. Otherwise localStorage would make
      // the library appear before hydration and React would warn.
      merge: (persisted, current) => {
        const saved = (persisted ?? {}) as Partial<PlayerState>;
        const volume =
          typeof saved.volume === 'number' && Number.isFinite(saved.volume)
            ? Math.max(0, Math.min(1, saved.volume))
            : current.volume;
        const tracks = sanitizePersistedTracks(
          Array.isArray(saved.tracks) ? saved.tracks : current.tracks
        );
        const currentTrack = saved.currentTrack
          ? stripRuntimeTrackFields(saved.currentTrack)
          : current.currentTrack;
        const playlists = normalizePlaylists(
          Array.isArray(saved.playlists) ? saved.playlists : current.playlists
        );
        const baseState: PlayerState = {
          ...current,
          ...saved,
          tracks,
          playlists,
          currentTrack,
          volume,
          isPlaying: false,
          progress: 0,
        };
        const reconciled = reconcilePlayback(baseState, tracks, playlists, {
          isPlaying: false,
        });
        return {
          ...baseState,
          ...reconciled,
          volume,
          isPlaying: false,
          progress: 0,
        };
      },
      partialize: (s) => ({
        tracks: s.tracks,
        playlists: s.playlists,
        currentTrack: s.currentTrack,
        volume: s.volume,
        shuffle: s.shuffle,
        repeatMode: s.repeatMode,
        ownerId: s.ownerId,
        libraryUpdatedAt: s.libraryUpdatedAt,
        queuePlaylistId: s.queuePlaylistId,
        queue: s.queue,
        playOrder: s.playOrder,
        currentEntryId: s.currentEntryId,
      }),
      onRehydrateStorage: () => (state) => {
        // Never autoplay after a reload; browsers block it anyway.
        if (state) {
          state.isPlaying = false;
          state.progress = 0;
          state.duration = isUsableDuration(state.currentTrack?.duration)
            ? state.currentTrack.duration
            : 0;
        }
      },
    }
  )
);
