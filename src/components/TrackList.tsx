'use client';

// AURORA_PATCH: TrackList v3 - Clean CLI aesthetics
import { Play, Pause, Search, Trash2 } from 'lucide-react';
import { useMemo, useState } from 'react';
import { isQueueSelectionMode } from '@/lib/downloadQueue';
import { useDownloadQueueStore } from '@/store/useDownloadQueueStore';
import { usePlayerStore } from '@/store/usePlayerStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { AddToPlaylistMenu } from './AddToPlaylistMenu';
import { TrackArt } from './TrackArt';
import { useDependencyInstallerStore } from '@/store/useDependencyInstallerStore';
// AURORA_FIX_TRACKLIST_DUR_V1
import { isUsableDuration } from '@/lib/audioDuration';
import { thumbnailUrl } from '@/lib/media';
import { formatTime, cn } from '@/lib/utils';
import type { SearchResult, Track } from '@/types';

const PAGE_SIZE = 100;

interface TrackListProps {
  results: SearchResult[] | null;
  title?: string;
  mode: 'search' | 'library';
  onClearResults?: () => void;
  allowRemove?: boolean;
  /** Optional library subset (e.g. Home's recent tracks) instead of all tracks. */
  sourceTracks?: Track[];
}

export function TrackList({
  results,
  title,
  mode,
  onClearResults,
  allowRemove = false,
  sourceTracks,
}: TrackListProps) {
  const storeTracks = usePlayerStore((s) => s.tracks);
  const tracks = sourceTracks ?? storeTracks;
  const removeTrack = usePlayerStore((s) => s.removeTrack);
  const setCurrentTrack = usePlayerStore((s) => s.setCurrentTrack);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);

  const ytdlpEnabled = useSettingsStore((s) => s.plugins.ytdlp);
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';
  const openInstaller = useDependencyInstallerStore((s) => s.openInstaller);
  const selectedItems = useDownloadQueueStore((s) => s.selectedItems);
  const addSelection = useDownloadQueueStore((s) => s.addSelection);
  const removeSelection = useDownloadQueueStore((s) => s.removeSelection);
  const isBusy = useDownloadQueueStore((s) => s.isBusy);
  const downloadSingle = useDownloadQueueStore((s) => s.downloadSingle);
  const [downloading, setDownloading] = useState<string | null>(null);
  const [filter, setFilter] = useState('');
  const [notice, setNotice] = useState<string | null>(null);
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);

  const list = useMemo(() => {
    if (mode === 'search') return results ?? [];
    const f = filter.trim().toLowerCase();
    if (!f) return tracks;
    return tracks.filter(
      (t) =>
        t.title.toLowerCase().includes(f) ||
        t.author.toLowerCase().includes(f)
    );
  }, [mode, results, tracks, filter]);

  const visibleList = useMemo(
    () => list.slice(0, visibleCount),
    [list, visibleCount]
  );

  const downloadAndPlay = async (r: SearchResult) => {
    if (!ytdlpEnabled) {
      setNotice(
        'Enable the YouTube Downloader (yt-dlp) plugin in Marketplace to download external audio.'
      );
      return;
    }
    if (downloading || isBusy) return;
    setDownloading(r.id);
    try {
      const track = await downloadSingle(r);
      setCurrentTrack(track);
    } catch (e) {
      setNotice(
        `Download failed: ${e instanceof Error ? e.message : String(e)}`
      );
    } finally {
      setDownloading(null);
    }
  };

  // Empty state for search mode
  if (mode === 'search' && (!results || results.length === 0)) {
    return (
      <div className={`border border-[var(--term-border)] bg-[var(--term-bg-panel)] font-mono text-xs ${glass ? 'flex flex-col items-center gap-2 rounded-2xl px-5 py-12 text-center' : 'p-5'}`}>
        {glass && <Search className="h-6 w-6 text-[var(--term-border-bright)]" />}
        <p className="text-[var(--term-text-bright)] font-semibold text-sm">
          {glass ? 'No tracks found yet' : 'No tracks found. Type to search or import.'}
        </p>
        <p className={`text-[var(--term-text-muted)] text-xs ${glass ? 'max-w-sm' : 'mt-2'}`}>
          Search YouTube online or import local MP3 files to start playback.
        </p>
      </div>
    );
  }

  return (
    <div className="font-mono text-xs space-y-3">
      {/* Table Header Section */}
      <div className="flex items-center justify-between gap-3 flex-wrap border-b border-[var(--term-border)] pb-2.5">
        <div className="flex items-center gap-2">
          <span className="text-[var(--term-text-bright)] font-semibold text-sm">
            {title ?? (mode === 'search' ? 'Search Results' : 'Music Library')}
          </span>
          <span className="text-[11px] text-[var(--term-text-muted)]">
            {glass ? (
              <span className="glass-pill text-[10px]">
                {list.length} {list.length === 1 ? 'track' : 'tracks'}
              </span>
            ) : (
              <>({list.length} {list.length === 1 ? 'track' : 'tracks'})</>
            )}
          </span>
        </div>

        <div className="flex items-center gap-2">
          {mode === 'library' && tracks.length > 0 && (
            <div className={glass ? 'glass-filter flex items-center gap-2 px-3 py-1.5' : 'flex items-center gap-1.5'}>
              {glass ? (
                <Search className="h-3.5 w-3.5 text-[var(--term-text-muted)]" />
              ) : (
                <span className="text-[var(--term-text-muted)]">Filter:</span>
              )}
              <input
                value={filter}
                onChange={(e) => {
                  setFilter(e.target.value);
                  setVisibleCount(PAGE_SIZE);
                }}
                placeholder="Filter title or artist..."
                className={glass
                  ? 'w-44 bg-transparent text-[12px] text-[var(--term-text-bright)] outline-none placeholder:text-[var(--term-text-muted)]'
                  : 'bg-[var(--term-bg-input)] border border-[var(--term-border)] h-7 px-2.5 text-xs text-[var(--term-text-bright)] placeholder:text-[var(--term-text-dim)] focus:outline-none focus:border-[var(--term-border-bright)] rounded-none'}
              />
            </div>
          )}

          {mode === 'search' && onClearResults && (
            <button
              onClick={onClearResults}
              className="px-2.5 py-1 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] text-xs"
            >
              {glass ? 'Clear' : '[ Clear ]'}
            </button>
          )}
        </div>
      </div>

      {/* Row items */}
      <div className="space-y-1">
        {notice && (
          <div className="border border-amber-900 bg-amber-950/30 px-3 py-2 text-[11px] text-amber-200 flex items-start justify-between gap-3">
            <span>{notice}</span>
            <div className="flex shrink-0 items-center gap-2">
              {/yt-dlp|ffmpeg/i.test(notice) && (
                <button
                  type="button"
                  onClick={openInstaller}
                  className={glass ? 'glass-pill-btn !py-1.5 !text-amber-100' : 'border border-amber-600 px-2 py-0.5 font-semibold text-amber-100'}
                >
                  {glass ? 'Install Dependencies' : '[ INSTALL DEPENDENCIES ]'}
                </button>
              )}
              <button
                type="button"
                onClick={() => setNotice(null)}
                className="shrink-0 text-amber-300 hover:text-amber-100"
              >
                {glass ? 'Dismiss' : '[ Dismiss ]'}
              </button>
            </div>
          </div>
        )}
        {visibleList.map((item, i) => {
          const isSearch = mode === 'search';
          const track = item as Track;
          const sr = item as SearchResult;
          const isImported = !isSearch && track.source === 'imported';

          const id = isSearch ? sr.id : track.id;
          const thumbnail = isSearch ? sr.thumbnail : track.thumbnail;
          const displayTitle = isSearch ? sr.title : track.title;
          const author = isSearch ? sr.author : track.author;
          const duration = isSearch ? sr.duration : track.duration;

          const isCurrent = currentTrack?.id === id;
          const isLoading = downloading === id;
          const isSelected = isSearch && selectedItems.some((entry) => entry.id === id);
          const selectionMode = isQueueSelectionMode(selectedItems);
          const indexNum = String(i + 1).padStart(2, '0');

          return (
            <div
              key={`${mode}-${id}`}
              onClick={() => {
                if (isSearch) {
                  return;
                } else if (isImported) {
                  setNotice(
                    `"${track.title}" is imported Spotify metadata and has no audio source yet. Search YouTube to add a playable version.`
                  );
                } else {
                  setCurrentTrack(track);
                }
              }}
              className={cn(
                'group border p-2.5 flex items-center gap-3 select-none transition-none',
                isImported ? 'cursor-default' : 'cursor-pointer',
                isCurrent
                  ? 'border-[var(--term-border-bright)] bg-[var(--term-bg-hover)]'
                  : 'border-[var(--term-border)] bg-[var(--term-bg-panel)] hover:bg-[var(--term-bg-hover)] hover:border-[var(--term-text-muted)]'
              )}
            >
              {/* Index Indicator */}
              <div className="w-8 shrink-0 text-xs font-semibold">
                {isCurrent ? (
                  <span className="text-[var(--term-border-bright)] font-bold">
                    <span className="inline-flex items-center gap-1">{isPlaying ? <Play className="w-3 h-3 inline fill-current" /> : <Pause className="w-3 h-3 inline fill-current" />}{indexNum}</span>
                  </span>
                ) : (
                  <span className="text-[var(--term-text-dim)]">{indexNum}</span>
                )}
              </div>

              {/* Thumbnail */}
              <div className="relative h-9 w-9 shrink-0 border border-[var(--term-border)] bg-[var(--term-bg-input)] overflow-hidden">
                <TrackArt
                  src={thumbnail ? thumbnailUrl(thumbnail, 128) : ''}
                  className="h-full w-full object-cover grayscale"
                />
              </div>

              {/* Title & Artist */}
              <div className="flex-1 min-w-0 pr-2">
                <p className="text-xs font-semibold text-[var(--term-text-bright)] truncate">
                  {displayTitle}
                </p>
                <p className="text-[11px] text-[var(--term-text-muted)] truncate">
                  {author}
                  {!isSearch && track.album ? ` — ${track.album}` : ''}
                </p>
              </div>

              {isImported && (
                <span className="shrink-0 border border-[var(--term-border)] px-1.5 py-0.5 text-[10px] uppercase text-[var(--term-text-dim)]">
                  Imported
                </span>
              )}

              {/* Duration */}
              <div className="text-[11px] text-[var(--term-text-muted)] tabular-nums shrink-0 w-14 text-right">
                {isUsableDuration(duration) ? formatTime(duration) : '--:--'}
              </div>

              {/* Actions */}
              <div
                className="group/download flex items-center gap-1.5 shrink-0"
                onClick={(e) => e.stopPropagation()}
              >
                {!isSearch && <AddToPlaylistMenu trackId={id} compact={glass} />}

                {isSearch ? (
                  <>
                    <button
                      onClick={() => void downloadAndPlay(sr)}
                      disabled={isLoading || (isBusy && !isLoading)}
                      title={
                        ytdlpEnabled
                          ? 'Download this external track into the local library'
                          : 'Enable the optional yt-dlp plugin to download'
                      }
                      className="px-2.5 py-1 border border-[var(--term-border-bright)] text-[var(--term-text-bright)] hover:bg-[var(--term-invert-bg)] hover:text-[var(--term-invert-text)] transition-none text-xs disabled:opacity-40"
                    >
                      {glass
                        ? isLoading
                          ? 'Downloading...'
                          : ytdlpEnabled
                            ? 'Download'
                            : 'Downloader Off'
                        : isLoading
                          ? '[ Downloading... ]'
                          : ytdlpEnabled
                            ? '[ Download ]'
                            : '[ Downloader Off ]'}
                    </button>
                    <label
                      className={cn(
                        'inline-flex h-6 w-6 cursor-pointer items-center justify-center border border-[var(--term-border)] text-[var(--term-text-bright)] transition-opacity',
                        selectionMode
                          ? 'opacity-100'
                          : 'pointer-events-none opacity-0 group-hover/download:pointer-events-auto group-hover/download:opacity-100 group-focus-within/download:pointer-events-auto group-focus-within/download:opacity-100'
                      )}
                      title={
                        isSelected
                          ? 'Remove from download selection'
                          : 'Add to download selection'
                      }
                    >
                      <input
                        type="checkbox"
                        checked={isSelected}
                        onChange={() =>
                          isSelected
                            ? removeSelection(id)
                            : addSelection(sr)
                        }
                        aria-label={`${isSelected ? 'Remove' : 'Add'} ${sr.title} ${
                          isSelected ? 'from' : 'to'
                        } download selection`}
                        className="h-3.5 w-3.5 accent-[var(--term-border-bright)]"
                      />
                    </label>
                  </>
                ) : (
                  <button
                    onClick={() => {
                      if (isImported) {
                        setNotice(
                          `"${track.title}" is imported Spotify metadata and has no audio source yet. Search YouTube to add a playable version.`
                        );
                        return;
                      }
                      setCurrentTrack(track);
                    }}
                    disabled={isImported}
                    className={glass
                      ? `glass-row-play disabled:opacity-40 ${isCurrent ? 'glass-row-play-active' : ''}`
                      : 'px-2.5 py-1 border border-[var(--term-border)] text-[var(--term-text)] hover:border-[var(--term-border-bright)] hover:bg-[var(--term-invert-bg)] hover:text-[var(--term-invert-text)] transition-none text-xs disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-[var(--term-text)]'}
                    aria-label={isImported ? 'No audio' : isCurrent && isPlaying ? 'Pause' : 'Play'}
                  >
                    {glass ? (
                      isCurrent && isPlaying ? (
                        <Pause className="h-3.5 w-3.5 fill-current" />
                      ) : (
                        <Play className="h-3.5 w-3.5 fill-current" />
                      )
                    ) : isImported ? (
                      '[ No Audio ]'
                    ) : isCurrent && isPlaying ? (
                      '[ Pause ]'
                    ) : (
                      '[ Play ]'
                    )}
                  </button>
                )}

                {allowRemove && !isSearch && (
                  <button
                    onClick={() => removeTrack(id)}
                    aria-label="Remove track"
                    title="Remove from library"
                    className={glass
                      ? 'glass-row-play text-red-300 hover:!border-red-400 hover:!bg-red-500/20 hover:!text-red-200'
                      : 'px-2 py-1 border border-red-900 text-red-400 hover:bg-red-600 hover:text-black transition-none text-xs'}
                  >
                    {glass ? <Trash2 className="h-3.5 w-3.5" /> : '[ Del ]'}
                  </button>
                )}
              </div>
            </div>
          );
        })}
        {mode === 'library' && list.length > visibleList.length && (
          <div className="flex items-center justify-between border border-[var(--term-border)] bg-[var(--term-bg-panel)] px-3 py-2 text-[11px] text-[var(--term-text-muted)]">
            <span>
              Showing {visibleList.length} of {list.length} tracks
            </span>
            <button
              onClick={() => setVisibleCount((count) => count + PAGE_SIZE)}
              className="border border-[var(--term-border)] px-2 py-1 text-[var(--term-text-bright)] hover:border-[var(--term-border-bright)]"
            >
              {glass ? 'Show More' : '[ Show More ]'}
            </button>
          </div>
        )}
      </div>

      {/* Empty library state */}
      {mode === 'library' && tracks.length === 0 && (
        <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-6 text-center text-xs">
          <p className="text-[var(--term-text-bright)] font-semibold mb-1">
            No tracks found in library.
          </p>
          <p className="text-[var(--term-text-muted)]">
            Import MP3 files from your disk or search YouTube to add music.
          </p>
        </div>
      )}

      {/* Filter matched 0 items */}
      {mode === 'library' &&
        tracks.length > 0 &&
        list.length === 0 &&
        filter.trim() !== '' && (
          <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 text-xs text-[var(--term-text-muted)]">
            No tracks matching &ldquo;{filter}&rdquo;.
          </div>
        )}
    </div>
  );
}
