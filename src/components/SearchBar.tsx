'use client';

// AURORA_FIX_SEARCHBAR_YTDLP_V1
import { apiFetch } from '@/lib/api';
import { useState } from 'react';
import { Search, X } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDependencyInstallerStore } from '@/store/useDependencyInstallerStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { Button } from './ui/Button';
import { ImportButton } from './ImportButton';
import type { SearchResult } from '@/types';

interface SearchBarProps {
  onResults: (results: SearchResult[]) => void;
  mode?: 'music' | 'external';
}

export function SearchBar({ onResults, mode = 'music' }: SearchBarProps) {
  const external = mode === 'external';
  const ytdlpEnabled = useSettingsStore((s) => s.plugins.ytdlp);
  const uiMode = useSettingsStore((s) => s.uiMode);
  const glass = uiMode === 'glass';
  const openInstaller = useDependencyInstallerStore((s) => s.openInstaller);
  const [q, setQ] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const searchYouTube = async () => {
    if (!q.trim() || loading) return;
    if (external && !ytdlpEnabled) {
      setError('Enable the YouTube Downloader (yt-dlp) plugin in Marketplace before searching external sources.');
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const params = new URLSearchParams({ q: q.trim() });
      if (external) {
        params.set('mode', 'external');
        params.set('external', '1');
      }
      const res = await apiFetch(`/api/search?${params.toString()}`);
      const data = await res.json();
      if (!res.ok) throw new Error(data.error || 'Search failed');
      onResults(data.results || []);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Search failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="w-full font-mono text-xs">
      <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-3 space-y-3">
        {/* Search Input */}
        <div className={cn('flex items-center gap-2.5', glass && 'relative')}>
          {glass ? (
            <Search className="pointer-events-none absolute left-3.5 h-4 w-4 text-[var(--term-text-muted)]" />
          ) : (
            <span className="text-[var(--term-border-bright)] font-bold select-none text-sm">
              &gt;
            </span>
          )}
          <div className={cn('flex-1', glass && 'flex items-center gap-2')}>
            <input
              value={q}
              onChange={(e) => setQ(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') searchYouTube();
              }}
              placeholder={
                external
                  ? 'Search yt-dlp sources (external downloads)...'
                  : 'Search tracks and artists on YouTube Music...'
              }
              className={cn(
                'w-full bg-[var(--term-bg-input)] border border-[var(--term-border)] text-sm text-[var(--term-text-bright)] placeholder:text-[var(--term-text-muted)] focus:outline-none focus:border-[var(--term-border-bright)]',
                glass
                  ? 'h-11 rounded-full pl-10 pr-4 text-[13px]'
                  : 'h-9 px-3 rounded-none'
              )}
            />
            {glass && (
              <button
                type="button"
                onClick={searchYouTube}
                disabled={loading || !q.trim()}
                className="glass-pill-btn glass-pill-btn-primary shrink-0 disabled:opacity-40"
              >
                <Search className="h-3.5 w-3.5" />
                {loading ? 'Searching...' : 'Search'}
              </button>
            )}
          </div>
        </div>

        {external && (
          <p className="text-[11px] leading-relaxed text-[var(--term-text-muted)]">
            {glass
              ? 'External source mode queries youtube.com via yt-dlp on demand. Nothing is downloaded until you click Download.'
              : 'External source mode: queries youtube.com via yt-dlp on demand. Nothing is downloaded until you explicitly click [ Download ].'}
          </p>
        )}

        {/* Action Button Row */}
        <div className="flex items-center justify-between flex-wrap gap-2 pt-2 border-t border-[var(--term-border)]">
          <div className="flex items-center gap-2 flex-wrap">
            {!glass && (
              <Button
                onClick={searchYouTube}
                disabled={loading || !q.trim()}
                size="md"
                variant="primary"
              >
                {loading
                  ? '[ Searching... ]'
                  : external
                    ? '[ Search yt-dlp ]'
                    : '[ Search YouTube Music ]'}
              </Button>
            )}
            {q && (
              glass ? (
                <button
                  type="button"
                  onClick={() => setQ('')}
                  className="glass-pill inline-flex items-center gap-1 text-[11px]"
                >
                  <X className="h-3 w-3" /> Clear
                </button>
              ) : (
                <Button onClick={() => setQ('')} size="md" variant="ghost">
                  [ Clear ]
                </Button>
              )
            )}
          </div>

          <ImportButton />
        </div>
      </div>

      {error && (
        <div className="mt-2 flex flex-wrap items-center justify-between gap-2 p-2.5 border border-red-800 bg-red-950/40 text-red-300 text-xs">
          <span className="min-w-0 break-words">
            <span className="font-bold text-red-400">Error:</span> {error}
          </span>
          {/yt-dlp|ffmpeg/i.test(error) && (
            <button
              type="button"
              onClick={openInstaller}
              className={glass ? 'glass-pill-btn !border-red-400/50 !py-1.5 !text-red-100' : 'shrink-0 border border-red-500 px-2 py-1 font-semibold text-red-100'}
            >
              {glass ? 'Install Dependencies' : '[ INSTALL DEPENDENCIES ]'}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
