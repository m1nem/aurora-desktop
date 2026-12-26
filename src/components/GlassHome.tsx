'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import {
  Search,
  Library,
  ListMusic,
  Settings,
  Play,
  Pause,
  AudioLines,
} from 'lucide-react';
import { usePlayerStore } from '@/store/usePlayerStore';
import { AddToPlaylistMenu } from './AddToPlaylistMenu';
import { isUsableDuration } from '@/lib/audioDuration';
import { thumbnailUrl } from '@/lib/media';
import { formatTime, cn } from '@/lib/utils';

const WAVE_BARS = [8, 14, 22, 30, 18, 34, 46, 28, 52, 38, 24, 44, 32, 20, 12, 7];

export function GlassHome() {
  const tracks = usePlayerStore((s) => s.tracks);
  const playlists = usePlayerStore((s) => s.playlists);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const setCurrentTrack = usePlayerStore((s) => s.setCurrentTrack);
  const play = usePlayerStore((s) => s.play);
  const pause = usePlayerStore((s) => s.pause);
  const [filter, setFilter] = useState('');

  const recent = useMemo(
    () => tracks.slice(-8).reverse(),
    [tracks]
  );
  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return recent;
    return recent.filter(
      (t) =>
        t.title.toLowerCase().includes(q) ||
        t.author.toLowerCase().includes(q)
    );
  }, [recent, filter]);

  const cards = [
    {
      href: '/search',
      title: 'Search YouTube',
      desc: 'Stream and download audio',
      icon: Search,
    },
    {
      href: '/library',
      title: 'Local Library',
      desc: `${tracks.length} indexed track${tracks.length === 1 ? '' : 's'}`,
      icon: Library,
    },
    {
      href: '/playlists',
      title: 'Playlists',
      desc: `${playlists.length} curated collection${playlists.length === 1 ? '' : 's'}`,
      icon: ListMusic,
    },
    {
      href: '/settings',
      title: 'Settings',
      desc: 'Themes, UI mode & RPC',
      icon: Settings,
    },
  ];

  return (
    <div className="space-y-4 text-[var(--glass-text)]">
      {/* Hero Spotlight */}
      <section className="glass-panel glass-hero relative p-6 sm:p-7">
        <div className="relative z-10 max-w-2xl">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-2xl font-semibold tracking-tight text-[var(--glass-text)] sm:text-3xl">
              AuroraMP
            </h1>
            <span className="glass-pill text-[11px] font-medium">
              Liquid Glass
            </span>
          </div>
          <p className="mt-2 max-w-xl text-[13px] leading-relaxed text-[var(--glass-text-muted)]">
            Modern desktop audio player with local library, streaming search,
            synchronized lyrics, and reactive visuals.
          </p>
          <div className="mt-5 flex flex-wrap items-center gap-2.5">
            <Link href="/search" className="glass-pill-btn glass-pill-btn-primary">
              <Search className="h-4 w-4" />
              Search YouTube
            </Link>
            <Link href="/library" className="glass-pill-btn">
              <Library className="h-4 w-4" />
              Open Library
            </Link>
          </div>
        </div>

        {/* Decorative translucent waveform */}
        <div
          className={cn(
            'glass-wave pointer-events-none absolute right-4 top-1/2 hidden h-32 w-[38%] -translate-y-1/2 items-center justify-end gap-1.5 sm:flex',
            isPlaying && 'glass-wave-active'
          )}
          aria-hidden
        >
          {WAVE_BARS.map((height, i) => (
            <span
              key={i}
              className="glass-wave-bar"
              style={{
                height: `${height}px`,
                animationDelay: `${(i % 7) * -0.24}s`,
              }}
            />
          ))}
        </div>
      </section>

      {/* Quick Actions Bento */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {cards.map(({ href, title, desc, icon: Icon }) => (
          <Link key={href} href={href} className="glass-card flex items-center gap-3 p-4">
            <span className="glass-icon-badge grid h-10 w-10 shrink-0 place-items-center rounded-2xl">
              <Icon className="h-4.5 w-4.5" strokeWidth={1.8} />
            </span>
            <span className="min-w-0">
              <span className="block text-[13px] font-semibold text-[var(--glass-text)]">
                {title}
              </span>
              <span className="mt-0.5 block truncate text-[11px] text-[var(--glass-text-muted)]">
                {desc}
              </span>
            </span>
          </Link>
        ))}
      </div>

      {/* Recently Added */}
      <section className="glass-panel p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-[15px] font-semibold text-[var(--glass-text)]">
            Recently Added Tracks
          </h2>
          <div className="glass-filter flex items-center gap-2 px-3 py-1.5">
            <Search className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
            <input
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Filter title or artist..."
              aria-label="Filter recently added tracks"
              className="w-44 bg-transparent text-[12px] text-[var(--glass-text)] outline-none placeholder:text-[var(--glass-text-muted)]"
            />
          </div>
        </div>

        <div className="mt-3 space-y-1.5">
          {filtered.map((track) => {
            const isCurrent = currentTrack?.id === track.id;
            const playing = isCurrent && isPlaying;
            return (
              <div
                key={track.id}
                onClick={() => setCurrentTrack(track)}
                className={cn(
                  'glass-track-row group flex cursor-pointer items-center gap-3 rounded-2xl px-3 py-2',
                  isCurrent && 'glass-track-row-active'
                )}
              >
                <div className="flex h-8 w-7 shrink-0 items-center justify-center">
                  {isCurrent ? (
                    <span className={cn('glass-eq', playing && 'glass-eq-active')} aria-hidden>
                      <span />
                      <span />
                      <span />
                      <span />
                    </span>
                  ) : (
                    <span className="text-[11px] tabular-nums text-[var(--glass-text-muted)]">
                      {String(filtered.indexOf(track) + 1).padStart(2, '0')}
                    </span>
                  )}
                </div>

                <div className="glass-cover h-10 w-10 shrink-0 overflow-hidden">
                  {track.thumbnail ? (
                    // eslint-disable-next-line @next/next/no-img-element
                    <img
                      src={thumbnailUrl(track.thumbnail, 128)}
                      alt=""
                      loading="lazy"
                      decoding="async"
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <div className="grid h-full w-full place-items-center text-xs text-[var(--glass-text-muted)]">
                      ♪
                    </div>
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] font-medium text-[var(--glass-text)]">
                    {track.title}
                  </p>
                  <p className="truncate text-[11px] text-[var(--glass-text-muted)]">
                    {track.author}
                    {track.album ? ` — ${track.album}` : ''}
                  </p>
                </div>

                <span className="hidden w-12 shrink-0 text-right text-[11px] tabular-nums text-[var(--glass-text-muted)] sm:block">
                  {isUsableDuration(track.duration)
                    ? formatTime(track.duration)
                    : '--:--'}
                </span>

                <div
                  className="flex shrink-0 items-center gap-1.5"
                  onClick={(e) => e.stopPropagation()}
                >
                  <AddToPlaylistMenu trackId={track.id} compact />
                  <button
                    type="button"
                    onClick={() => {
                      if (isCurrent) {
                        if (isPlaying) pause();
                        else play();
                      } else {
                        setCurrentTrack(track);
                      }
                    }}
                    aria-label={playing ? 'Pause' : 'Play'}
                    title={playing ? 'Pause' : 'Play'}
                    className="glass-row-play"
                  >
                    {playing ? (
                      <Pause className="h-3.5 w-3.5 fill-current" />
                    ) : (
                      <Play className="h-3.5 w-3.5 fill-current" />
                    )}
                  </button>
                </div>
              </div>
            );
          })}

          {recent.length === 0 && (
            <div className="glass-empty-state flex flex-col items-center gap-2 rounded-2xl px-4 py-10 text-center">
              <AudioLines className="h-6 w-6 text-[var(--glass-accent)]" />
              <p className="text-[13px] font-medium text-[var(--glass-text)]">
                No tracks in your library yet
              </p>
              <p className="text-[11px] text-[var(--glass-text-muted)]">
                Import MP3 files or search YouTube to add music.
              </p>
            </div>
          )}
          {recent.length > 0 && filtered.length === 0 && (
            <p className="py-6 text-center text-[12px] text-[var(--glass-text-muted)]">
              No recent tracks matching &ldquo;{filter}&rdquo;.
            </p>
          )}
        </div>
      </section>
    </div>
  );
}
