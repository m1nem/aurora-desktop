import { invoke } from '@tauri-apps/api/core';
import { usePlayerStore } from '@/store/usePlayerStore';
import type { Track } from '@/types';

export type OsPlaybackState = 'playing' | 'paused' | 'stopped';

export interface OsMediaMetadata {
  title: string;
  artist: string;
  album?: string;
  duration?: number;
  coverUrl?: string;
}

export interface OsMediaUpdate {
  metadata?: OsMediaMetadata | null;
  playback?: {
    state: OsPlaybackState;
    position: number;
    duration?: number;
  };
  volume?: number;
}

let warned = false;

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function updateOsMedia(payload: OsMediaUpdate): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await invoke('media_controls_update', { payload });
  } catch (error) {
    if (!warned) {
      warned = true;
      console.warn('Could not update OS media controls:', error);
    }
  }
}

export function osCoverUrl(track: Track): string | undefined {
  const thumb = (track.thumbnail || '').trim();
  if (/^https?:\/\//i.test(thumb)) return thumb;
  if (/^file:\/\//i.test(thumb)) return thumb;
  if (track.filePath) {
    let normalized = track.filePath.replace(/\\/g, '/');
    if (!normalized.startsWith('/')) normalized = `/${normalized}`;
    return `file://${encodeURI(normalized)}`;
  }
  return undefined;
}

export function mediaMetadataForTrack(track: Track): OsMediaMetadata {
  return {
    title: track.title || 'Unknown title',
    artist: track.author || 'Unknown artist',
    album: track.album || (track.source === 'local' ? 'Local Library' : track.source === 'youtube' ? 'YouTube Music' : track.source === 'imported' ? 'Imported Playlist' : 'AuroraMP'),
    duration: Number.isFinite(track.duration) && track.duration > 0 ? track.duration : undefined,
    coverUrl: osCoverUrl(track),
  };
}

export function syncCurrentTrackToOs(): void {
  const state = usePlayerStore.getState();
  const track = state.currentTrack;
  if (!track) {
    void updateOsMedia({
      metadata: null,
      playback: { state: 'stopped', position: 0 },
    });
    return;
  }
  void updateOsMedia({
    metadata: mediaMetadataForTrack(track),
    playback: {
      state: state.isPlaying ? 'playing' : 'paused',
      position: Math.max(0, state.progress || 0),
      duration: state.duration || track.duration || 0,
    },
  });
}
