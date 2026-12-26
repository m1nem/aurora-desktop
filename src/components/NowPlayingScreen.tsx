import { nativeAudio } from '@/lib/nativeAudio';
import { useEffect, useState, useCallback } from 'react';
import { usePlayerStore } from '@/store/usePlayerStore';
import { LyricsView } from './LyricsView';
import { Slider } from './ui/Slider';
import { VolumeSlider } from './ui/VolumeSlider';
import { formatTime } from '@/lib/utils';
import { isUsableDuration } from '@/lib/audioDuration';
import { FullModeVisualizer } from './FullModeVisualizer';
import { useSettingsStore } from '@/store/useSettingsStore';
import { thumbnailUrl } from '@/lib/media';
import { TrackArt } from './TrackArt';
import { AuroraLogo } from './AuroraLogo';
import { SkipBack, SkipForward, Play, Pause, Volume2, VolumeX, X } from 'lucide-react';

interface NowPlayingScreenProps {
  open: boolean;
  onClose: () => void;
}

async function setWindowFullscreen(enabled: boolean): Promise<void> {
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    return;
  } catch {
    // Browser fallback (vite preview / unsupported window permissions).
  }
  try {
    if (enabled && !document.fullscreenElement) {
    } else if (!enabled && document.fullscreenElement) {
    }
  } catch {
    // Fullscreen is best-effort; the overlay remains usable.
  }
}

export function NowPlayingScreen({ open, onClose }: NowPlayingScreenProps) {

  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const progress = usePlayerStore((s) => s.progress);
  const duration = usePlayerStore((s) => s.duration);
  const volume = usePlayerStore((s) => s.volume);
  const play = usePlayerStore((s) => s.play);
  const pause = usePlayerStore((s) => s.pause);
  const next = usePlayerStore((s) => s.next);
  const prev = usePlayerStore((s) => s.prev);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const setProgress = usePlayerStore((s) => s.setProgress);
  const visualizationEnabled = useSettingsStore((s) => s.visualizationEnabled);
  const visualizationAccent = useSettingsStore(
    (s) => s.playerCustomization.accentColor
  );
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';

  // AURORA_FIX_FULLSCREEN_PLAYER_V1
  useEffect(() => {
    if (!open) return;
    let enteredDomFullscreen = false;
    void setWindowFullscreen(true).then(() => {
      enteredDomFullscreen = Boolean(document.fullscreenElement);
    });

    const onFullscreenChange = () => {
      if (enteredDomFullscreen && !document.fullscreenElement) {
        onClose();
      }
    };

    const onKey = (event: KeyboardEvent) => {
      const tag = (event.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;

      if (event.key === 'Escape' || event.key === 'F11' || event.key.toLowerCase() === 'f') {
        event.preventDefault();
        onClose();
      } else if (event.key === ' ') {
        event.preventDefault();
        const state = usePlayerStore.getState();
        if (state.isPlaying) state.pause();
        else state.play();
      }
    };

        window.addEventListener('keydown', onKey);
    return () => {
            window.removeEventListener('keydown', onKey);
      void setWindowFullscreen(false);
    };
  }, [open, onClose]);

  if (!open) return null;

  const safeDuration = isUsableDuration(duration) ? duration : 0;
  const artwork = currentTrack?.thumbnail ?? '';
  const seekTo = (value: number) => {
    if (!Number.isFinite(value)) return;
    const limit = safeDuration > 0 ? safeDuration : Number.POSITIVE_INFINITY;
    const clamped = Math.max(0, Math.min(value, limit));
    const audio = nativeAudio;
    if (audio) {
      try {
        audio.currentTime = clamped;
      } catch {
        // Metadata may still be loading.
      }
    }
    setProgress(clamped);
  };

  return (
    <div className={`glass-overlay fixed inset-x-0 bottom-0 top-9 z-[150] flex flex-col overflow-hidden bg-[var(--term-bg)] font-mono text-[var(--term-text)]`}>
      <header className="flex shrink-0 items-center justify-between border-b border-[var(--term-border)] px-4 py-2">
        <div className="flex min-w-0 items-center gap-2.5">
          <AuroraLogo className="h-5 w-5 text-[var(--term-border-bright)]" />
          <div className="min-w-0">
          <div className={glass
            ? 'text-[10px] font-medium tracking-[0.16em] text-[var(--term-text-muted)]'
            : 'text-[10px] uppercase tracking-[0.25em] text-[var(--term-text-muted)]'}>
            {glass ? 'Now Playing' : 'AuroraMP / Now Playing'}
          </div>
          <div className="truncate text-sm font-semibold text-[var(--term-text-bright)]">
            {currentTrack?.title ?? 'No track loaded'}
          </div>
          </div>
        </div>
        {glass ? (
          <button
            type="button"
            onClick={onClose}
            className="glass-pill inline-flex items-center gap-2 px-3 py-1.5 text-[11px] font-medium"
          >
            <X className="h-3.5 w-3.5" />
            Exit
            <kbd className="rounded-md border border-[var(--glass-border)] bg-[var(--glass-input)] px-1.5 py-0.5 text-[9px] text-[var(--term-text-muted)]">
              Esc
            </kbd>
          </button>
        ) : (
          <button
            type="button"
            onClick={onClose}
            className="border border-[var(--term-border)] px-3 py-1 text-xs text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
          >
            [ EXIT FULLSCREEN · ESC ]
          </button>
        )}
      </header>

      <main className="flex min-h-0 flex-1 flex-col overflow-y-auto landscape:grid landscape:grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)] landscape:overflow-hidden">
        <section
          data-full-mode-visualizer
          className={`glass-fullstage relative flex shrink-0 flex-col items-center justify-center gap-3 border-b border-[var(--term-border)] p-4 landscape:min-h-0 landscape:gap-4 landscape:overflow-y-auto landscape:border-b-0 landscape:border-r ${glass ? 'glass-fullstage-glass' : ''}`}
        >
          {visualizationEnabled && (
            <FullModeVisualizer
              trackKey={currentTrack?.id ?? ''}
              accentColor={visualizationAccent}
            />
          )}
          <div
            data-visualization-artwork
            className={glass
              ? 'glass-artwork relative z-10 aspect-square w-full max-w-[min(28vh,16rem)] shrink-0 overflow-hidden landscape:max-w-[min(48vh,28rem)]'
              : 'relative z-10 aspect-square w-full max-w-[min(28vh,16rem)] shrink-0 border border-[var(--term-border)] bg-[var(--term-bg-input)] landscape:max-w-[min(48vh,28rem)]'}
          >
            <TrackArt
              src={artwork ? thumbnailUrl(artwork, 512) : ''}
              className="h-full w-full object-cover"
            />
          </div>

          <div className="relative z-10 w-full max-w-xl text-center">
            <h1 className="truncate text-xl font-bold text-[var(--term-text-bright)]">
              {currentTrack?.title ?? 'Nothing playing'}
            </h1>
            <p className="truncate text-sm text-[var(--term-text-muted)]">
              {currentTrack?.author ?? 'Choose a track in the library'}
            </p>
          </div>

          <div
            data-visualization-controls
            className="relative z-10 flex w-full max-w-xl flex-col gap-2"
          >
            <div className="flex items-center justify-center gap-3">
              <button
                type="button"
                onClick={prev}
                aria-label="Previous track"
                className={glass
                  ? 'glass-icon-btn !h-11 !w-11'
                  : 'border border-[var(--term-border)] px-3 py-1 text-xs text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
              >
                {glass ? <SkipBack className="h-5 w-5" /> : <>[ |&lt;&lt; ]</>}
              </button>
              <button
                type="button"
                onClick={() => (isPlaying ? pause() : play())}
                aria-label={isPlaying ? 'Pause' : 'Play'}
                className={glass
                  ? 'glass-play-btn !h-14 !w-14 shadow-[0_10px_36px_var(--glass-accent-glow)]'
                  : 'border border-[var(--term-border-bright)] bg-[var(--term-bg-input)] px-5 py-1.5 text-sm font-bold text-[var(--term-text-bright)] hover:bg-[var(--term-invert-bg)] hover:text-[var(--term-invert-text)]'}
              >
                {glass ? (
                  isPlaying ? <Pause className="h-6 w-6 fill-current" /> : <Play className="h-6 w-6 fill-current" />
                ) : isPlaying ? (
                  '[ PAUSE ]'
                ) : (
                  '[ PLAY ]'
                )}
              </button>
              <button
                type="button"
                onClick={next}
                aria-label="Next track"
                className={glass
                  ? 'glass-icon-btn !h-11 !w-11'
                  : 'border border-[var(--term-border)] px-3 py-1 text-xs text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
              >
                {glass ? <SkipForward className="h-5 w-5" /> : <>[ &gt;&gt;| ]</>}
              </button>
            </div>

            <div className="flex items-center gap-2">
              <span className="w-12 text-right text-[11px] tabular-nums text-[var(--term-text-muted)]">
                {formatTime(progress)}
              </span>
              <Slider
                value={progress}
                max={safeDuration > 0 ? safeDuration : 1}
                step={0.1}
                onChange={seekTo}
                ariaLabel="Seek in fullscreen player"
              />
              <span className="w-12 text-[11px] tabular-nums text-[var(--term-text-muted)]">
                {safeDuration > 0 ? formatTime(safeDuration) : '--:--'}
              </span>
            </div>

            <div className={glass
              ? 'glass-volume mx-auto mt-1 flex w-fit items-center gap-2 px-3 py-2 text-[11px] text-[var(--term-text-muted)]'
              : 'flex items-center justify-center gap-2 pt-1 text-[11px] text-[var(--term-text-muted)]'}>
              {glass ? (
                <button
                  type="button"
                  onClick={() => setVolume(volume > 0 ? 0 : 0.8)}
                  aria-label={volume > 0 ? 'Mute' : 'Unmute'}
                  className="text-[var(--glass-text-muted)] hover:text-[var(--glass-text)]"
                >
                  {volume > 0 ? <Volume2 className="h-4 w-4" /> : <VolumeX className="h-4 w-4" />}
                </button>
              ) : (
                <span>VOL</span>
              )}
              <VolumeSlider value={volume} onChange={setVolume} className="w-28" />
              <span className="w-9 text-right tabular-nums">
                {Math.round(volume * 100)}%
              </span>
            </div>
          </div>
        </section>

        <section className="flex min-h-[15rem] flex-1 flex-col p-3 landscape:min-h-0">
          <LyricsView className="min-h-0 flex-1" />
        </section>
      </main>
    </div>
  );
}
