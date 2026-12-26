import { Play, Pause, ArrowLeft, ArrowRight, Trash2, ListMusic } from 'lucide-react';
// AURORA_PATCH: PlaylistsView v5 - stable entries, ordered CSV import, drag reorder
'use client';

import {
  apiDownloadTrack,
  apiExportPlaylistCsv,
  apiFetch,
  apiMatchPlaylistCsvTrack,
  apiParsePlaylistCsv,
} from '@/lib/api';
import { useRef, useState } from 'react';
import { usePlayerStore } from '@/store/usePlayerStore';
import { useAuthStore } from '@/store/useAuthStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { getCachedAudioUrl } from '@/lib/audioCache';
import { isUsableDuration } from '@/lib/audioDuration';
import { isTauriAssetUrl, trackMediaUrl } from '@/lib/media';
import { getPlaylistEntries } from '@/lib/playlistEntries';
import {
  findReusableLibraryTrack,
  playlistNameFromFile,
} from '@/lib/csvPlaylistImport';
import { formatTime, cn } from '@/lib/utils';
import type { SearchResult, Track } from '@/types';

interface ImportFailure {
  index: number;
  title: string;
  artist: string;
  stage: 'search' | 'match' | 'download';
  reason: string;
}

interface ImportSuccess {
  index: number;
  title: string;
  artist: string;
  trackTitle: string;
  reused: boolean;
}

interface ImportSummary {
  playlistId: string;
  playlistName: string;
  total: number;
  processed: number;
  imported: number;
  reused: number;
  failed: number;
  skipped: number;
  cancelled: boolean;
  successes: ImportSuccess[];
  failures: ImportFailure[];
}

const MAX_SUMMARY_ROWS = 200;
const PLAYLIST_PAGE_SIZE = 100;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function PlaylistsView() {
  const playlists = usePlayerStore((s) => s.playlists);
  const tracks = usePlayerStore((s) => s.tracks);
  const createPlaylist = usePlayerStore((s) => s.createPlaylist);
  const deletePlaylist = usePlayerStore((s) => s.deletePlaylist);
  const renamePlaylist = usePlayerStore((s) => s.renamePlaylist);
  const addTrackToPlaylist = usePlayerStore((s) => s.addTrackToPlaylist);
  const removePlaylistEntry = usePlayerStore((s) => s.removePlaylistEntry);
  const reorderPlaylistEntries = usePlayerStore(
    (s) => s.reorderPlaylistEntries
  );
  const playPlaylist = usePlayerStore((s) => s.playPlaylist);
  const playPlaylistEntry = usePlayerStore((s) => s.playPlaylistEntry);
  const updateTrack = usePlayerStore((s) => s.updateTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const currentEntryId = usePlayerStore((s) => s.currentEntryId);
  const queuePlaylistId = usePlayerStore((s) => s.queuePlaylistId);
  const user = useAuthStore((s) => s.user);
  const ytdlpEnabled = useSettingsStore((s) => s.plugins.ytdlp);
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';

  const fileInput = useRef<HTMLInputElement>(null);
  const importCancelledRef = useRef(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [newName, setNewName] = useState('');
  const [offlineBusy, setOfflineBusy] = useState(false);
  const [offlineStatus, setOfflineStatus] = useState<string | null>(null);
  const [importBusy, setImportBusy] = useState(false);
  const [importProgress, setImportProgress] = useState(0);
  const [importStatus, setImportStatus] = useState<string | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const [importSummary, setImportSummary] = useState<ImportSummary | null>(null);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportStatus, setExportStatus] = useState<string | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [renameValue, setRenameValue] = useState('');
  const [dragEntryId, setDragEntryId] = useState<string | null>(null);
  const [visibleEntryCount, setVisibleEntryCount] = useState(
    PLAYLIST_PAGE_SIZE
  );

  const active = playlists.find((p) => p.id === selected) || null;
  const activeEntries = active
    ? getPlaylistEntries(active).map((entry) => ({
        entryId: entry.entryId as string,
        trackId: entry.trackId as string,
        track: tracks.find((track) => track.id === entry.trackId),
      }))
    : [];
  const activeTracks = activeEntries
    .map((entry) => entry.track)
    .filter((track): track is Track => !!track);
  const playableTracks = activeTracks.filter(
    (track) =>
      track.source !== 'imported' && Boolean(track.url || track.filePath)
  );
  const isActiveQueue = Boolean(active && queuePlaylistId === active.id);
  const visibleEntries = activeEntries.slice(0, visibleEntryCount);

  const handleCreate = () => {
    const n = newName.trim();
    if (!n) return;
    const id = createPlaylist(n);
    setNewName('');
    setSelected(id);
    setVisibleEntryCount(PLAYLIST_PAGE_SIZE);
    setRenaming(false);
  };

  const exportCsv = async () => {
    if (!user || exportBusy) return;
    setExportBusy(true);
    setExportStatus(null);
    try {
      const result = await apiExportPlaylistCsv();
      setExportStatus(`CSV written to ${result.filePath}`);
    } catch (error) {
      setExportStatus(
        error instanceof Error ? error.message : 'CSV export failed.'
      );
    } finally {
      setExportBusy(false);
    }
  };

  const importCsv = (file: File | null) => {
    if (!file) return;
    if (importBusy) return;
    if (!file.name.toLowerCase().endsWith('.csv')) {
      setImportError('Choose a CSV file exported from Exportify.');
      return;
    }
    if (file.size > 8 * 1024 * 1024) {
      setImportError('The CSV file must be smaller than 8 MB.');
      return;
    }
    if (!ytdlpEnabled) {
      setImportError(
        'Enable the YouTube Downloader (yt-dlp) plugin in Marketplace before importing. Aurora matches each row on YouTube Music and downloads it as MP3.'
      );
      return;
    }

    setImportBusy(true);
    setImportProgress(1);
    setImportError(null);
    setImportSummary(null);
    setImportStatus('Parsing CSV...');
    importCancelledRef.current = false;

    void (async () => {
      try {
        const content = await file.text();
        const preview = await apiParsePlaylistCsv(content);
        if (preview.rows.length === 0) {
          throw new Error('The CSV file does not contain any tracks.');
        }

        const playlistName = playlistNameFromFile(file.name);
        const playlistId = createPlaylist(playlistName);
        setSelected(playlistId);
        setVisibleEntryCount(PLAYLIST_PAGE_SIZE);
        setRenaming(false);

        const failures: ImportFailure[] = [];
        const successes: ImportSuccess[] = [];
        let imported = 0;
        let reused = 0;
        let processed = 0;
        const total = preview.rows.length;

        // Rows are processed one at a time in CSV order. The original `index`
        // is carried through to the summary, and successful tracks are appended
        // in this same order, so a failed row can never reorder later tracks.
        for (let i = 0; i < preview.rows.length; i += 1) {
          if (importCancelledRef.current) break;
          const row = preview.rows[i];

          setImportStatus(
            `[ ${i + 1}/${total} ] Searching: ${row.title}${
              row.artist ? ` — ${row.artist}` : ''
            }`
          );
          setImportProgress(Math.max(2, Math.round((processed / total) * 90)));

          let matched: SearchResult | null = null;
          try {
            const outcome = await apiMatchPlaylistCsvTrack({
              title: row.title,
              artists: row.artists,
              duration: row.duration,
              album: row.album,
            });
            matched = outcome.matched?.track ?? null;
            if (!matched) {
              failures.push({
                index: row.index,
                title: row.title,
                artist: row.artist,
                stage: 'match',
                reason: outcome.reason ?? 'No confident YouTube Music match.',
              });
              processed += 1;
              continue;
            }
          } catch (error) {
            failures.push({
              index: row.index,
              title: row.title,
              artist: row.artist,
              stage: 'search',
              reason: errorMessage(error),
            });
            processed += 1;
            continue;
          }

          const state = usePlayerStore.getState();
          let track = findReusableLibraryTrack(state.tracks, matched) as
            | Track
            | null;
          let wasReused = false;

          if (track) {
            reused += 1;
            wasReused = true;
          } else {
            setImportStatus(
              `[ ${i + 1}/${total} ] Downloading: ${matched.title}`
            );
            try {
              const result = await apiDownloadTrack(matched, true);
              const downloaded = result.track;
              track = downloaded;
              const player = usePlayerStore.getState();
              if (player.tracks.some((item) => item.id === downloaded.id)) {
                player.updateTrack(downloaded.id, downloaded);
              } else {
                player.addTrack(downloaded);
              }
            } catch (error) {
              failures.push({
                index: row.index,
                title: row.title,
                artist: row.artist,
                stage: 'download',
                reason: errorMessage(error),
              });
              processed += 1;
              continue;
            }
          }

          if (!track) {
            failures.push({
              index: row.index,
              title: row.title,
              artist: row.artist,
              stage: 'download',
              reason: 'The matched track did not produce playable audio.',
            });
            processed += 1;
            continue;
          }

          addTrackToPlaylist(playlistId, track.id);
          successes.push({
            index: row.index,
            title: row.title,
            artist: row.artist,
            trackTitle: track.title,
            reused: wasReused,
          });
          imported += 1;
          processed += 1;
          setImportProgress(
            Math.max(2, Math.round((processed / total) * 90))
          );
        }

        const cancelled = importCancelledRef.current;
        setImportSummary({
          playlistId,
          playlistName,
          total,
          processed,
          imported,
          reused,
          failed: failures.length,
          skipped: preview.skipped,
          cancelled,
          successes,
          failures,
        });
        setImportProgress(100);
        setImportStatus(
          cancelled
            ? `Import cancelled after ${processed}/${total} row(s).`
            : `Processed ${processed}/${total} row(s): ${imported} added (${reused} reused from library), ${failures.length} failed or unmatched.`
        );
      } catch (error) {
        setImportStatus(null);
        setImportError(
          error instanceof Error
            ? error.message
            : 'Could not import the CSV file.'
        );
      } finally {
        setImportBusy(false);
      }
    })();
  };

  /**
   * Makes the playlist playable offline on this device. YouTube tracks are
   * downloaded into the local media root with yt-dlp when missing, and remote
   * audio is written to CacheStorage. Local asset files are only verified.
   */
  const syncPlaylistToDevice = async () => {
    if (!active || activeTracks.length === 0 || offlineBusy) return;

    setOfflineBusy(true);
    let done = 0;
    let failed = 0;
    let unsupported = 0;

    for (let i = 0; i < activeTracks.length; i++) {
      const track = activeTracks[i];

      if (track.source === 'imported') {
        unsupported += 1;
        continue;
      }

      setOfflineStatus(`[ ${i + 1}/${activeTracks.length} ] ${track.title}`);

      try {
        let playableUrl = trackMediaUrl(track);

        if (track.source === 'youtube' && /^[A-Za-z0-9_-]{11}$/.test(track.id)) {
          if (!ytdlpEnabled && !track.filePath) {
            unsupported += 1;
            continue;
          }
          const params = new URLSearchParams({
            id: track.id,
            title: track.title,
            author: track.author,
            duration: String(track.duration || 0),
            thumbnail: track.thumbnail || '',
            external: '1',
          });
          const res = await apiFetch(`/api/download?${params.toString()}`);
          if (res.ok) {
            const data = await res.json();
            if (data.url) {
              playableUrl = trackMediaUrl(
                (data.track as Track | undefined) ?? {
                  ...track,
                  url: data.url as string,
                }
              );
              if (data.track?.filePath || data.url !== track.url) {
                updateTrack(track.id, {
                  url: data.url as string,
                  filePath: data.track?.filePath,
                });
              }
            }
          }
        }

        if (isTauriAssetUrl(playableUrl)) {
          // The file already lives in the app data directory. Verify that the
          // asset protocol can read it; creating a Blob here would only leak
          // an object URL that nothing plays.
          const response = await fetch(playableUrl);
          if (!response.ok) {
            throw new Error(`asset protocol returned HTTP ${response.status}`);
          }
        } else {
          const cachedUrl = await getCachedAudioUrl(playableUrl);
          if (cachedUrl.startsWith('blob:')) {
            URL.revokeObjectURL(cachedUrl);
          }
        }
        done++;
      } catch (err) {
        console.warn('[playlist sync] Could not cache', track.title, err);
        failed++;
      }
    }

    setOfflineStatus(
      `Cached ${done}/${activeTracks.length} track(s)${
        failed > 0 ? ` — ${failed} failed` : ''
      }${
        unsupported > 0
          ? ` — ${unsupported} imported track(s) have no audio source yet`
          : ''
      }.`
    );
    setOfflineBusy(false);
  };

  const handleDropOnEntry = (targetEntryId: string) => {
    if (!active || !dragEntryId || dragEntryId === targetEntryId) return;
    const from = activeEntries.findIndex(
      (entry) => entry.entryId === dragEntryId
    );
    const to = activeEntries.findIndex(
      (entry) => entry.entryId === targetEntryId
    );
    if (from >= 0 && to >= 0) {
      reorderPlaylistEntries(active.id, from, to);
    }
    setDragEntryId(null);
  };

  return (
    <div className="space-y-4 font-mono text-xs">
      <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h1 className="text-base font-bold text-[var(--term-text-bright)]">
              Playlists
            </h1>
            <p className="text-[var(--term-text-muted)] text-xs mt-1 leading-relaxed">
              Group indexed local and streaming audio tracks into custom sequential
              playlists, or import a Spotify playlist exported with Exportify.
            </p>
          </div>

          <div className="flex flex-col items-end gap-1 shrink-0">
            <button
              onClick={() => fileInput.current?.click()}
              disabled={!ytdlpEnabled || importBusy}
              title={
                ytdlpEnabled
                  ? 'Import an Exportify CSV into a new playlist'
                  : 'Enable the YouTube Downloader (yt-dlp) plugin to import'
              }
              className="glass-pill-btn glass-pill-btn-primary h-9 px-4 font-semibold disabled:opacity-40"
            >
              {glass
                ? importBusy
                  ? 'Importing...'
                  : 'Import Playlist (CSV)'
                : importBusy
                  ? '[ Importing... ]'
                  : '[ Import Playlist (CSV) ]'}
            </button>
            <input
              ref={fileInput}
              type="file"
              accept=".csv,text/csv"
              className="hidden"
              onChange={(e) => {
                importCsv(e.target.files?.[0] ?? null);
                e.target.value = '';
              }}
            />
            {!ytdlpEnabled && (
              <span className="text-[10px] text-[var(--term-text-dim)]">
                Enable YouTube Downloader in Marketplace to import.
              </span>
            )}
          </div>
        </div>

        {importBusy && (
          <div className="mt-3 space-y-1" role="status" aria-live="polite">
            <div className="h-1.5 w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] overflow-hidden">
              <div
                className="h-full bg-[var(--term-border-bright)] transition-[width] duration-150"
                style={{ width: `${importProgress}%` }}
              />
            </div>
            <div className="flex items-center justify-between gap-3">
              <p className="text-[11px] text-[var(--term-text-muted)] truncate">
                {importStatus}
              </p>
              <button
                type="button"
                onClick={() => {
                  importCancelledRef.current = true;
                  setImportStatus(
                    'Cancelling after the current track...'
                  );
                }}
                className="shrink-0 border border-[var(--term-border)] px-2 py-0.5 text-[10px] text-[var(--term-text-muted)] hover:border-red-800 hover:text-red-300"
              >
                {glass ? 'Cancel' : '[ Cancel ]'}
              </button>
            </div>
          </div>
        )}

        {!importBusy && importStatus && (
          <p
            className="mt-3 border border-[var(--term-border)] bg-[var(--term-bg-input)] px-2.5 py-2 text-[11px] text-[var(--term-text-muted)]"
            role="status"
            aria-live="polite"
          >
            {importStatus}
          </p>
        )}

        {importError && (
          <p className="mt-3 border border-red-900 bg-red-950/40 px-2.5 py-2 text-[11px] text-red-300">
            {importError}
          </p>
        )}

        {importSummary && (
          <div className="mt-3 border border-[var(--term-border)] bg-[var(--term-bg-input)] p-2.5 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-[11px] text-[var(--term-text)]">
                <span className="font-semibold text-[var(--term-text-bright)]">
                  {importSummary.playlistName}
                </span>
                {' — '}
                {importSummary.imported}/{importSummary.total} imported,{' '}
                {importSummary.processed}/{importSummary.total} processed
                {importSummary.reused > 0
                  ? ` (${importSummary.reused} reused)`
                  : ''}
                {importSummary.failed > 0
                  ? `, ${importSummary.failed} failed`
                  : ''}
                {importSummary.skipped > 0
                  ? `, ${importSummary.skipped} skipped row(s)`
                  : ''}
                {importSummary.cancelled ? ', cancelled' : ''}
              </div>
              <button
                type="button"
                onClick={() => setImportSummary(null)}
                className="border border-[var(--term-border)] px-2 py-0.5 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
              >
                {glass ? 'Dismiss' : '[ Dismiss ]'}
              </button>
            </div>
            {importSummary.successes.length > 0 && (
              <div className="max-h-32 overflow-y-auto space-y-0.5 border-t border-[var(--term-border)] pt-2">
                {importSummary.successes
                  .slice(0, MAX_SUMMARY_ROWS)
                  .map((success) => (
                  <div
                    key={`${success.index}-${success.trackTitle}`}
                    className="text-[11px] leading-relaxed text-[var(--term-text-muted)]"
                  >
                    <span className="text-emerald-300">
                      Row {success.index + 1}
                    </span>
                    {': '}
                    <span className="text-[var(--term-text-bright)]">
                      {success.title}
                    </span>
                    {success.artist ? ` — ${success.artist}` : ''}
                    {success.reused && (
                      <span className="text-[10px] text-[var(--term-text-dim)]">
                        {' '}
                        (reused from library)
                      </span>
                    )}
                  </div>
                ))}
                {importSummary.successes.length > MAX_SUMMARY_ROWS && (
                  <div className="text-[10px] text-[var(--term-text-dim)]">
                    + {importSummary.successes.length - MAX_SUMMARY_ROWS}{' '}
                    more imported track(s).
                  </div>
                )}
              </div>
            )}
            {importSummary.failures.length > 0 && (
              <div className="max-h-40 overflow-y-auto space-y-1 border-t border-[var(--term-border)] pt-2">
                {importSummary.failures
                  .slice(0, MAX_SUMMARY_ROWS)
                  .map((failure) => (
                  <div
                    key={`${failure.index}-${failure.stage}`}
                    className="text-[11px] leading-relaxed text-[var(--term-text-muted)]"
                  >
                    <span className="text-red-300">
                      Row {failure.index + 1}
                    </span>
                    {': '}
                    <span className="text-[var(--term-text-bright)]">
                      {failure.title}
                    </span>
                    {failure.artist ? ` — ${failure.artist}` : ''}
                    <span className="block text-[10px] text-[var(--term-text-dim)] pl-4">
                      {failure.stage === 'download'
                        ? 'Download failed: '
                        : failure.stage === 'search'
                          ? 'Search failed: '
                          : 'No confident match: '}
                      {failure.reason}
                    </span>
                  </div>
                ))}
                {importSummary.failures.length > MAX_SUMMARY_ROWS && (
                  <div className="text-[10px] text-[var(--term-text-dim)]">
                    + {importSummary.failures.length - MAX_SUMMARY_ROWS} more
                    failed/unmatched row(s).
                  </div>
                )}
              </div>
            )}
          </div>
        )}
      </div>

      {!active ? (
        <div className="space-y-4">
          {/* Create new playlist box */}
          <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-3 flex flex-wrap items-center gap-2">
            {!glass && <span className="text-[var(--term-border-bright)] font-bold">&gt;</span>}
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
              placeholder="New playlist name..."
              className="flex-1 min-w-[200px] h-10 px-4 bg-[var(--term-bg-input)] border border-[var(--term-border)] text-xs text-[var(--term-text-bright)] placeholder:text-[var(--term-text-muted)] focus:outline-none focus:border-[var(--term-border-bright)] rounded-full"
            />
            <button
              onClick={handleCreate}
              disabled={!newName.trim()}
              className={glass
                ? 'glass-pill-btn glass-pill-btn-primary h-10 px-4 font-semibold disabled:opacity-40'
                : 'h-9 px-4 border border-[var(--term-border-bright)] text-[var(--term-text-bright)] hover:bg-[var(--term-invert-bg)] hover:text-[var(--term-invert-text)] font-semibold disabled:opacity-40 transition-none'}
            >
              {glass ? 'Create Playlist' : '[ + Create Playlist ]'}
            </button>
            <button
              type="button"
              onClick={exportCsv}
              disabled={!user || exportBusy || playlists.length === 0}
              title={
                user
                  ? 'Write all playlists to a CSV file in the Aurora data directory'
                  : 'Sign in to export playlists'
              }
              className={glass
                ? 'glass-pill-btn h-10 px-4 font-semibold disabled:opacity-40'
                : 'h-9 px-4 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] font-semibold disabled:opacity-40 transition-none'}
            >
              {glass
                ? exportBusy
                  ? 'Exporting...'
                  : 'Export CSV'
                : exportBusy
                  ? '[ Exporting... ]'
                  : '[ Export CSV ]'}
            </button>
          </div>

          {exportStatus && (
            <p className="border border-[var(--term-border)] bg-[var(--term-bg-input)] px-2.5 py-2 text-[11px] leading-relaxed text-[var(--term-text-muted)] break-all">
              {exportStatus}
            </p>
          )}

          {playlists.length === 0 ? (
            <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-6 text-center">
              <p className="text-[var(--term-text-bright)] font-semibold mb-1">
                No playlists yet.
              </p>
              <p className="text-[var(--term-text-muted)]">
                Create a playlist above to organize your music collections.
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
              {playlists.map((p, idx) => (
                <div
                  key={p.id}
                  onClick={() => {
                    setSelected(p.id);
                    setVisibleEntryCount(PLAYLIST_PAGE_SIZE);
                    setRenaming(false);
                    setDragEntryId(null);
                  }}
                  className={cn(
                    glass
                      ? 'glass-card p-4 cursor-pointer select-none flex flex-col justify-between gap-3'
                      : 'border bg-[var(--term-bg-panel)] p-3.5 cursor-pointer hover:bg-[var(--term-bg-hover)] transition-none select-none flex flex-col justify-between',
                    !glass &&
                      (queuePlaylistId === p.id
                        ? 'border-[var(--term-border-bright)]'
                        : 'border-[var(--term-border)] hover:border-[var(--term-border-bright)]')
                  )}
                >
                  <div className="flex items-start gap-3">
                    {glass && (
                      <span className="glass-icon-badge grid h-11 w-11 shrink-0 place-items-center rounded-2xl">
                        <ListMusic className="h-5 w-5" strokeWidth={1.7} />
                      </span>
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2 text-[11px] text-[var(--term-text-dim)] border-b border-[var(--term-border)] pb-1.5 mb-2">
                        <span>
                          {glass ? `Playlist ${idx + 1}` : `Playlist ${String(idx + 1).padStart(2, '0')}`}
                          {!glass && queuePlaylistId === p.id ? ' · ACTIVE' : ''}
                        </span>
                        <span className={glass ? 'glass-pill px-2 py-0.5 text-[10px]' : ''}>
                          {p.trackIds.length} {p.trackIds.length === 1 ? 'track' : 'tracks'}
                        </span>
                      </div>
                      <div className="text-sm font-semibold text-[var(--term-text-bright)] truncate">
                        {p.name}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center justify-between mt-1 pt-2 border-t border-[var(--term-border)]">
                    <span className="inline-flex items-center gap-1 text-[11px] text-[var(--term-border-bright)]">
                      {glass ? (
                        <>
                          Open <ArrowRight className="h-3.5 w-3.5" />
                        </>
                      ) : (
                        <>Open &gt;&gt;</>
                      )}
                    </span>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        if (confirm(`Delete playlist "${p.name}"?`)) {
                          deletePlaylist(p.id);
                        }
                      }}
                      aria-label={`Delete playlist ${p.name}`}
                      className={glass
                        ? 'glass-row-play text-red-300 hover:!border-red-400 hover:!bg-red-500/20 hover:!text-red-200'
                        : 'text-[11px] text-red-400 hover:text-red-300 border border-transparent hover:border-red-800 px-1'}
                    >
                      {glass ? <Trash2 className="h-3.5 w-3.5" /> : 'Delete'}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      ) : (
        <div className="space-y-4">
          <div className="flex items-center justify-between">
            <button
              onClick={() => {
                setSelected(null);
                setVisibleEntryCount(PLAYLIST_PAGE_SIZE);
                setRenaming(false);
                setDragEntryId(null);
              }}
              className="px-2.5 py-1 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
            >
              {glass ? (
                <span className="inline-flex items-center gap-1.5">
                  <ArrowLeft className="h-3.5 w-3.5" /> Back to playlists
                </span>
              ) : (
                <>&lt;&lt; Back to playlists</>
              )}
            </button>
          </div>

          <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 flex items-center justify-between gap-4 flex-wrap">
            <div className="min-w-0">
              <span className="text-[10px] text-[var(--term-text-dim)] uppercase">
                Active Playlist
              </span>
              {renaming ? (
                <div className="mt-0.5 flex flex-wrap items-center gap-2">
                  <input
                    value={renameValue}
                    onChange={(e) => setRenameValue(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        renamePlaylist(active.id, renameValue);
                        setRenaming(false);
                      } else if (e.key === 'Escape') {
                        setRenaming(false);
                        setRenameValue(active.name);
                      }
                    }}
                    autoFocus
                    aria-label="Playlist name"
                    className="h-8 px-2 bg-[var(--term-bg-input)] border border-[var(--term-border-bright)] text-sm font-bold text-[var(--term-text-bright)] focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => {
                      renamePlaylist(active.id, renameValue);
                      setRenaming(false);
                    }}
                    disabled={!renameValue.trim()}
                    className="border border-[var(--term-border-bright)] px-2 py-1 text-[11px] text-[var(--term-text-bright)] disabled:opacity-40"
                  >
                    Save
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setRenaming(false);
                      setRenameValue(active.name);
                    }}
                    className="border border-[var(--term-border)] px-2 py-1 text-[11px] text-[var(--term-text-muted)]"
                  >
                    Cancel
                  </button>
                </div>
              ) : (
                <div className="flex items-center gap-2 mt-0.5">
                  <h2 className="text-base font-bold text-[var(--term-text-bright)] truncate">
                    {active.name}
                  </h2>
                  <button
                    type="button"
                    onClick={() => {
                      setRenameValue(active.name);
                      setRenaming(true);
                    }}
                    className="glass-pill px-3 py-1 text-[11px] text-[var(--term-text-muted)]"
                  >
                    {glass ? 'Rename' : '[ Rename ]'}
                  </button>
                  {isActiveQueue && (
                    <span className="border border-[var(--term-border-bright)] px-1.5 py-0.5 text-[10px] uppercase text-[var(--term-border-bright)]">
                      Playing from this playlist
                    </span>
                  )}
                </div>
              )}
              <p className="text-[11px] text-[var(--term-text-muted)]">
                {activeEntries.length} {activeEntries.length === 1 ? 'track' : 'tracks'}
                {isActiveQueue ? ' · active playback queue' : ''}
              </p>
            </div>
            {activeTracks.length > 0 && (
              <div className="flex items-center gap-2 flex-wrap">
                {playableTracks.length > 0 && (
                  <button
                    onClick={() => playPlaylist(active.id)}
                    className={glass ? 'glass-pill-btn glass-pill-btn-primary px-4 py-1.5 font-semibold' : 'px-3.5 py-1.5 border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)] font-semibold text-xs'}
                  >
                    {glass ? 'Play All' : '[ Play All ]'}
                  </button>
                )}
                <button
                  onClick={syncPlaylistToDevice}
                  disabled={offlineBusy}
                  title="Re-fetch missing audio and cache this playlist for offline playback on this device"
                  className={glass ? 'glass-pill-btn px-4 py-1.5 font-semibold disabled:opacity-40' : 'px-3.5 py-1.5 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] font-semibold text-xs disabled:opacity-40'}
                >
                  {glass
                    ? offlineBusy
                      ? 'Syncing...'
                      : 'Sync to Device'
                    : offlineBusy
                      ? '[ Syncing... ]'
                      : '[ Sync to Device ]'}
                </button>
              </div>
            )}
          </div>

          {offlineStatus && (
            <div className="border border-[var(--term-border)] bg-[var(--term-bg-input)] px-3 py-2 text-[11px] text-[var(--term-text-muted)]">
              {offlineStatus}
            </div>
          )}

          {activeEntries.length > 0 && playableTracks.length === 0 && (
            <div className="border border-amber-900 bg-amber-950/30 px-3 py-2 text-[11px] text-amber-200">
              This playlist has no playable audio yet. Imported Spotify metadata
              rows need to be matched and downloaded first.
            </div>
          )}

          {activeEntries.length === 0 ? (
            <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-6 text-center">
              <p className="text-[var(--term-text-bright)] font-semibold mb-1">
                Playlist is empty.
              </p>
              <p className="text-[var(--term-text-muted)]">
                Add tracks using the {glass ? 'plus' : '[+PL]'} button in the library.
              </p>
            </div>
          ) : (
            <div className="space-y-1">
              <p className="text-[10px] text-[var(--term-text-dim)]">
                Drag rows to reorder. The playback queue follows this order.
              </p>
              {visibleEntries.map((entry, i) => {
                const t = entry.track;
                const isCurrent =
                  isActiveQueue && currentEntryId === entry.entryId;
                const isImported = t?.source === 'imported';
                const missing = !t;
                const draggable = activeEntries.length > 1;
                return (
                  <div
                    key={entry.entryId}
                    draggable={draggable}
                    onDragStart={(e) => {
                      if (!draggable) return;
                      setDragEntryId(entry.entryId);
                      e.dataTransfer.effectAllowed = 'move';
                      e.dataTransfer.setData('text/plain', entry.entryId);
                    }}
                    onDragEnd={() => setDragEntryId(null)}
                    onDragOver={(e) => {
                      if (!draggable || !dragEntryId) return;
                      e.preventDefault();
                      e.dataTransfer.dropEffect = 'move';
                    }}
                    onDrop={(e) => {
                      if (!draggable) return;
                      e.preventDefault();
                      handleDropOnEntry(entry.entryId);
                    }}
                    onClick={() => {
                      if (!t) {
                        setOfflineStatus(
                          'This playlist entry no longer exists in your library.'
                        );
                        return;
                      }
                      if (isImported) {
                        setOfflineStatus(
                          `"${t.title}" is imported metadata and has no audio source yet. Search YouTube to add a playable version.`
                        );
                        return;
                      }
                      playPlaylistEntry(active.id, entry.entryId);
                    }}
                    className={cn(
                      'border p-2.5 flex items-center gap-3 select-none transition-none',
                      missing || isImported
                        ? 'cursor-default'
                        : 'cursor-pointer',
                      dragEntryId === entry.entryId && 'opacity-50',
                      isCurrent
                        ? 'border-[var(--term-border-bright)] bg-[var(--term-bg-hover)]'
                        : 'border-[var(--term-border)] bg-[var(--term-bg-panel)] hover:bg-[var(--term-bg-hover)]'
                    )}
                  >
                    {draggable && (
                      <span
                        className="text-[var(--term-text-muted)] cursor-grab active:cursor-grabbing shrink-0 px-0.5"
                        title="Drag to reorder"
                        aria-hidden="true"
                        onClick={(e) => e.stopPropagation()}
                      >
                        ⋮⋮
                      </span>
                    )}
                    <span className="text-xs font-semibold w-8 shrink-0 text-[var(--term-text-dim)]">
                      {isCurrent ? (
                        isPlaying ? (
                          <Play className="w-3 h-3 inline text-[var(--term-border-bright)] fill-current" />
                        ) : (
                          <Pause className="w-3 h-3 inline text-[var(--term-border-bright)] fill-current" />
                        )
                      ) : (
                        String(i + 1).padStart(2, '0')
                      )}
                    </span>

                    <div className="flex-1 min-w-0">
                      <p className="text-xs font-semibold text-[var(--term-text-bright)] truncate">
                        {t ? t.title : 'Missing track'}
                      </p>
                      <p className="text-[11px] text-[var(--term-text-muted)] truncate">
                        {t
                          ? `${t.author}${t.album ? ` — ${t.album}` : ''}`
                          : 'This entry references a track that is no longer in your library.'}
                      </p>
                    </div>

                    {isImported && (
                      <span className="shrink-0 border border-[var(--term-border)] px-1.5 py-0.5 text-[10px] uppercase text-[var(--term-text-dim)]">
                        Imported
                      </span>
                    )}

                    <div className="text-[11px] text-[var(--term-text-muted)] tabular-nums shrink-0">
                      {t && isUsableDuration(t.duration)
                        ? formatTime(t.duration)
                        : '--:--'}
                    </div>

                    <div
                      className="flex items-center gap-1 shrink-0"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <button
                        type="button"
                        onClick={() =>
                          reorderPlaylistEntries(active.id, i, i - 1)
                        }
                        disabled={i === 0}
                        title="Move up"
                        className={glass
                          ? 'glass-icon-btn !h-8 !w-8 !border-[var(--glass-border)] !bg-[var(--glass-row)] !text-[13px] !text-[var(--glass-text)] disabled:opacity-30'
                          : 'px-1.5 py-0.5 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] text-[11px] disabled:opacity-30'}
                        aria-label="Move up"
                      >
                        ↑
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          reorderPlaylistEntries(active.id, i, i + 1)
                        }
                        disabled={i === activeEntries.length - 1}
                        title="Move down"
                        className={glass
                          ? 'glass-icon-btn !h-8 !w-8 !border-[var(--glass-border)] !bg-[var(--glass-row)] !text-[13px] !text-[var(--glass-text)] disabled:opacity-30'
                          : 'px-1.5 py-0.5 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] text-[11px] disabled:opacity-30'}
                        aria-label="Move down"
                      >
                        ↓
                      </button>
                      <button
                        onClick={() =>
                          removePlaylistEntry(active.id, entry.entryId)
                        }
                        className={glass
                          ? 'glass-icon-btn !h-8 !w-8 text-red-300 hover:!bg-red-500/20 hover:!text-red-200'
                          : 'px-2 py-0.5 border border-red-900 text-red-400 hover:bg-red-600 hover:text-black text-xs'}
                        title="Remove from playlist"
                        aria-label="Remove from playlist"
                      >
                        {glass ? <Trash2 className="h-3.5 w-3.5" /> : 'Remove'}
                      </button>
                    </div>
                  </div>
                );
              })}
              {activeEntries.length > visibleEntries.length && (
                <div className="flex items-center justify-between border border-[var(--term-border)] bg-[var(--term-bg-panel)] px-3 py-2 text-[11px] text-[var(--term-text-muted)]">
                  <span>
                    Showing {visibleEntries.length} of {activeEntries.length}{' '}
                    entries
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      setVisibleEntryCount(
                        (count) => count + PLAYLIST_PAGE_SIZE
                      )
                    }
                    className="border border-[var(--term-border)] px-2 py-1 text-[var(--term-text-bright)] hover:border-[var(--term-border-bright)]"
                  >
                    {glass ? 'Show More' : '[ Show More ]'}
                  </button>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
