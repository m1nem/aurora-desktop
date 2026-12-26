'use client';

import { useEffect, useMemo, useState } from 'react';
import { useDownloadQueueStore } from '@/store/useDownloadQueueStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useToastStore } from '@/store/useToastStore';
import { thumbnailUrl } from '@/lib/media';
import { TrackArt } from './TrackArt';

export function DownloadQueueBar() {
  const selectedItems = useDownloadQueueStore((state) => state.selectedItems);
  const jobs = useDownloadQueueStore((state) => state.jobs);
  const isBusy = useDownloadQueueStore((state) => state.isBusy);
  const isQueueRunning = useDownloadQueueStore((state) => state.isQueueRunning);
  const currentItemId = useDownloadQueueStore((state) => state.currentItemId);
  const queueStatus = useDownloadQueueStore((state) => state.queueStatus);
  const removeSelection = useDownloadQueueStore((state) => state.removeSelection);
  const clearSelection = useDownloadQueueStore((state) => state.clearSelection);
  const cancelQueue = useDownloadQueueStore((state) => state.cancelQueue);
  const runQueue = useDownloadQueueStore((state) => state.runQueue);
  const ytdlpEnabled = useSettingsStore((state) => state.plugins.ytdlp);
  const glass = useSettingsStore((state) => state.uiMode) === 'glass';
  const showToast = useToastStore((state) => state.showToast);
  const [expanded, setExpanded] = useState(false);
  const [playerHeight, setPlayerHeight] = useState(88);

  useEffect(() => {
    const player = document.querySelector('.player-shell');
    if (!player) return;

    const updateHeight = () =>
      setPlayerHeight(player.getBoundingClientRect().height);
    updateHeight();
    if (typeof ResizeObserver === 'undefined') {
      window.addEventListener('resize', updateHeight);
      return () => window.removeEventListener('resize', updateHeight);
    }

    const observer = new ResizeObserver(updateHeight);
    observer.observe(player);
    return () => observer.disconnect();
  }, []);

  const counts = useMemo(() => {
    const values = selectedItems.map(
      (item) => jobs[item.id]?.status ?? 'pending'
    );
    return {
      completed: values.filter((status) => status === 'completed').length,
      failed: values.filter((status) => status === 'failed').length,
      pending: values.filter(
        (status) => status === 'pending' || status === 'downloading'
      ).length,
    };
  }, [jobs, selectedItems]);

  if (selectedItems.length === 0) return null;

  const currentItem = selectedItems.find((item) => item.id === currentItemId);
  const canStart = selectedItems.some((item) => {
    const status = jobs[item.id]?.status ?? 'pending';
    return status !== 'completed' && status !== 'downloading';
  });
  const primaryLabel =
    counts.failed > 0 && counts.pending === 0
      ? 'Retry Failed'
      : canStart
        ? queueStatus === 'completed'
          ? 'Download Remaining'
          : 'Download All'
        : 'All Downloaded';

  return (
    <section
      aria-label="Download selection"
      className={`${glass ? 'glass-panel !rounded-2xl !border-[var(--glass-border-strong)] !bg-[var(--glass-surface-strong)]' : 'border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)]'} fixed left-2 right-2 z-40 mx-auto max-w-4xl font-mono text-xs shadow-lg`}
      style={{ bottom: `${playerHeight + 8}px` }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <strong className="text-[var(--term-text-bright)]">
              {selectedItems.length}{' '}
              {selectedItems.length === 1 ? 'song' : 'songs'} selected
            </strong>
            <span className="text-[var(--term-text-muted)]">
              {counts.completed} complete · {counts.failed} failed ·{' '}
              {counts.pending} pending
            </span>
          </div>
          <p aria-live="polite" className="mt-1 truncate text-[var(--term-text-muted)]">
            {isQueueRunning && currentItem
              ? `Downloading: ${currentItem.title}`
              : isBusy
                ? 'Another download is in progress.'
                : queueStatus === 'cancelled'
                  ? 'Queue paused. Pending songs are still selected.'
                  : queueStatus === 'completed' && counts.failed > 0
                    ? 'Some downloads failed. Retry them or remove them from the selection.'
                    : queueStatus === 'completed'
                      ? 'Queue complete.'
                      : 'Selection order is the download order.'}
          </p>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            onClick={() => setExpanded((value) => !value)}
            aria-expanded={expanded}
            className="border border-[var(--term-border)] px-2 py-1 text-[var(--term-text-muted)] hover:text-[var(--term-text-bright)]"
          >
            {glass ? (expanded ? 'Hide List' : 'Review') : expanded ? '[ Hide List ]' : '[ Review ]'}
          </button>
          {isQueueRunning ? (
            <button
              type="button"
              onClick={cancelQueue}
              className="border border-amber-700 px-2 py-1 text-amber-300 hover:bg-amber-950/40"
            >
              {glass ? 'Cancel Pending' : '[ Cancel Pending ]'}
            </button>
          ) : (
            <button
              type="button"
              disabled={isBusy || !canStart || !ytdlpEnabled}
              onClick={() => {
                void runQueue(counts.failed > 0 && counts.pending === 0).catch(
                  (error: unknown) =>
                    showToast(
                      `Could not run download queue: ${
                        error instanceof Error ? error.message : String(error)
                      }`
                    )
                );
              }}
              title={
                !ytdlpEnabled
                  ? 'Enable yt-dlp in Marketplace to download selected songs'
                  : undefined
              }
              className="border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] px-2.5 py-1 font-semibold text-[var(--term-invert-text)] hover:opacity-80 disabled:cursor-not-allowed disabled:opacity-40"
            >
              {glass ? primaryLabel : `[ ${primaryLabel} ]`}
            </button>
          )}
          <button
            type="button"
            disabled={isBusy}
            onClick={clearSelection}
            className="border border-red-900 px-2 py-1 text-red-300 hover:bg-red-950/40 disabled:opacity-40"
          >
            {glass ? 'Clear All' : '[ Clear All ]'}
          </button>
        </div>
      </div>

      {!ytdlpEnabled && (
        <p className="border-t border-[var(--term-border)] px-3 py-1.5 text-amber-300">
          Enable the YouTube Downloader (yt-dlp) plugin in Marketplace to start downloads.
        </p>
      )}

      {expanded && (
        <ol className="max-h-48 divide-y divide-[var(--term-border)] overflow-y-auto border-t border-[var(--term-border)]">
          {selectedItems.map((item, index) => {
            const job = jobs[item.id] ?? { status: 'pending' as const };
            return (
              <li
                key={item.id}
                className="flex items-center gap-2 px-3 py-2"
              >
                <span className="w-5 shrink-0 text-right tabular-nums text-[var(--term-text-dim)]">
                  {index + 1}.
                </span>
                <div className="h-8 w-12 shrink-0 overflow-hidden rounded-lg border border-[var(--term-border)] bg-[var(--term-bg-input)]">
                  <TrackArt
                    src={item.thumbnail ? thumbnailUrl(item.thumbnail, 128) : ''}
                    className="h-full w-full object-cover"
                  />
                </div>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[var(--term-text-bright)]">
                    {item.title}
                  </p>
                  <p className="truncate text-[10px] text-[var(--term-text-muted)]">
                    {item.author} · {job.status}
                    {job.error ? `: ${job.error}` : ''}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => removeSelection(item.id)}
                  aria-label={`Remove ${item.title} from download selection`}
                  className="shrink-0 border border-[var(--term-border)] px-2 py-1 text-[var(--term-text-muted)] hover:border-red-700 hover:text-red-300 disabled:opacity-40"
                >
                  {glass ? 'Remove' : '[ Remove ]'}
                </button>
              </li>
            );
          })}
        </ol>
      )}
    </section>
  );
}
