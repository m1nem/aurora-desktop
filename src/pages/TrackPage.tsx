'use client';

// AURORA_PATCH: Track Detail Page - Destination for Discord RPC "Show Track" button
import { Play } from 'lucide-react';
import { useParams } from 'next/navigation';
import { usePlayerStore } from '@/store/usePlayerStore';
// AURORA_FIX_TRACKPAGE_DUR_V1
import { isUsableDuration } from '@/lib/audioDuration';
import { formatTime } from '@/lib/utils';
import { useEffect, useRef, useState } from 'react';
import { apiInspectAudioQuality, type AudioQualityInfo } from '@/lib/api';
import { thumbnailUrl } from '@/lib/media';

export default function TrackDetailPage() {
  const params = useParams();
  const trackId = params?.id as string;

  const tracks = usePlayerStore((s) => s.tracks);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const setCurrentTrack = usePlayerStore((s) => s.setCurrentTrack);

  const [copied, setCopied] = useState(false);
  const [quality, setQuality] = useState<AudioQualityInfo | null>(null);
  const [qualityTrackId, setQualityTrackId] = useState<string | null>(null);
  const [qualityBusy, setQualityBusy] = useState(false);
  const [qualityError, setQualityError] = useState<string | null>(null);
  const copiedTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(
    () => () => {
      if (copiedTimer.current) clearTimeout(copiedTimer.current);
    },
    []
  );

  // Find track from library or fallback to currently playing track if matching
  const track =
    tracks.find((t) => t.id === trackId) ||
    (currentTrack?.id === trackId ? currentTrack : null);

  const handlePlay = () => {
    if (track) {
      setCurrentTrack(track);
    }
  };

  const handleCopyLink = () => {
    if (typeof window !== 'undefined') {
      navigator.clipboard.writeText(window.location.href);
      setCopied(true);
      if (copiedTimer.current) clearTimeout(copiedTimer.current);
      copiedTimer.current = setTimeout(() => {
        copiedTimer.current = null;
        setCopied(false);
      }, 2000);
    }
  };

  const inspectQuality = async () => {
    if (!track?.filePath) return;
    setQualityBusy(true);
    setQualityError(null);
    try {
      setQuality(await apiInspectAudioQuality(track.filePath));
      setQualityTrackId(track.id);
    } catch (error) {
      setQuality(null);
      setQualityTrackId(track.id);
      setQualityError(
        error instanceof Error ? error.message : 'Could not inspect this audio file.'
      );
    } finally {
      setQualityBusy(false);
    }
  };

  const displayedQuality = qualityTrackId === track?.id ? quality : null;

  return (
    <div className="space-y-5 font-mono text-xs max-w-2xl">
      <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <div className="text-[10px] text-[var(--term-text-muted)] uppercase tracking-wider mb-1">
          Track Details
        </div>
        <h1 className="text-base font-bold text-[var(--term-text-bright)]">
          {track ? track.title : `Track: ${decodeURIComponent(trackId || 'unknown')}`}
        </h1>
        <p className="text-xs text-[var(--term-text-muted)] mt-0.5">
          {track ? track.author : 'External Discord Activity Reference'}
        </p>
      </div>

      <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 space-y-4">
        <div className="flex items-start gap-4 flex-wrap sm:flex-nowrap">
          {/* Thumbnail / Waveform */}
          <div className="h-24 w-24 border border-[var(--term-border)] bg-[var(--term-bg-input)] shrink-0 overflow-hidden flex items-center justify-center">
            {track?.thumbnail ? (
              // eslint-disable-next-line @next/next/no-img-element
              <img
                src={thumbnailUrl(track.thumbnail, 256)}
                alt=""
                loading="lazy"
                decoding="async"
                className="h-full w-full object-cover grayscale"
              />
            ) : (
              <span className="text-2xl text-[var(--term-text-dim)] font-bold">♪</span>
            )}
          </div>

          {/* Metadata Grid */}
          <div className="flex-1 space-y-1.5 min-w-0">
            <div className="flex justify-between border-b border-[var(--term-border)] pb-1">
              <span className="text-[var(--term-text-muted)]">Track ID:</span>
              <span className="text-[var(--term-text-bright)] font-semibold truncate max-w-[200px]">
                {trackId}
              </span>
            </div>

            <div className="flex justify-between border-b border-[var(--term-border)] pb-1">
              <span className="text-[var(--term-text-muted)]">Duration:</span>
              <span className="text-[var(--term-text-bright)]">
                {isUsableDuration(track?.duration) ? formatTime(track.duration) : '--:--'}
              </span>
            </div>

            <div className="flex justify-between border-b border-[var(--term-border)] pb-1">
              <span className="text-[var(--term-text-muted)]">Source:</span>
              <span className="text-[var(--term-border-bright)] font-semibold uppercase">
                {track?.source || 'stream'}
              </span>
            </div>

          </div>
        </div>

        {/* Action Buttons */}
        <div className="pt-2 flex items-center gap-2 flex-wrap">
          <button
            onClick={handlePlay}
            disabled={!track}
            className="px-4 py-2 border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)] font-semibold text-xs hover:opacity-90 disabled:opacity-40"
          >
            [ <Play className="w-3 h-3 inline fill-current align-[-1px] mr-1" />Play Track in AuroraMP ]
          </button>


          <button
            onClick={handleCopyLink}
            className="px-3 py-2 border border-[var(--term-border)] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-white text-xs"
          >
            {copied ? '[ Copied! ]' : '[ Copy Share Link ]'}
          </button>
        </div>

        {!track && (
          <div className="p-3 border border-amber-900 bg-amber-950/30 text-amber-300 text-xs mt-3">
            Note: This track was opened from a Discord presence link. If it is not in your current local session, you can search for it using YouTube Search.
          </div>
        )}
      </div>

      <details className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4">
        <summary className="cursor-pointer font-semibold text-sm text-[var(--term-text-bright)]">
          Audio Quality Inspector
        </summary>
        <div className="mt-3 space-y-3">
          <p className="text-[var(--term-text-muted)]">
            Reads the local file&apos;s technical metadata. A lossless codec or
            high lossy bitrate does not prove the quality of the original source.
          </p>
          <button
            type="button"
            onClick={() => void inspectQuality()}
            disabled={!track?.filePath || qualityBusy}
            className="border border-[var(--term-border-bright)] px-3 py-1.5 text-[var(--term-text-bright)] hover:bg-[var(--term-invert-bg)] hover:text-[var(--term-invert-text)] disabled:opacity-40"
          >
            {qualityBusy ? '[ Inspecting... ]' : '[ Inspect Local File ]'}
          </button>
          {!track?.filePath && (
            <p className="text-amber-300">
              No managed local audio file is available for this track.
            </p>
          )}
          {qualityError && (
            <p role="alert" className="text-red-300">
              {qualityError}
            </p>
          )}
          {displayedQuality && (
            <>
              <dl className="grid grid-cols-1 gap-x-6 gap-y-1 sm:grid-cols-2">
                {[
                  ['Codec', displayedQuality.codec],
                  ['Container', displayedQuality.container],
                  [
                    'Bitrate',
                    displayedQuality.bitrateKbps
                      ? `${displayedQuality.bitrateKbps} kb/s`
                      : 'Unavailable',
                  ],
                  [
                    'Sample rate',
                    displayedQuality.sampleRateHz
                      ? `${displayedQuality.sampleRateHz} Hz`
                      : 'Unavailable',
                  ],
                  [
                    'Bit depth',
                    displayedQuality.bitDepth
                      ? `${displayedQuality.bitDepth} bit`
                      : 'Unavailable',
                  ],
                  [
                    'Channels',
                    displayedQuality.channels?.toString() ?? 'Unavailable',
                  ],
                  ['Duration', formatTime(displayedQuality.durationSeconds)],
                  [
                    'File size',
                    `${(displayedQuality.fileSizeBytes / 1024 / 1024).toFixed(2)} MiB`,
                  ],
                  [
                    'Codec class',
                    displayedQuality.losslessCodec == null
                      ? 'Unknown'
                      : displayedQuality.losslessCodec
                        ? 'Lossless codec'
                        : 'Lossy codec',
                  ],
                  ['Library source', track?.source ?? 'Unknown'],
                ].map(([label, value]) => (
                  <div
                    key={label}
                    className="flex justify-between gap-3 border-b border-[var(--term-border)] py-1"
                  >
                    <dt className="text-[var(--term-text-muted)]">{label}:</dt>
                    <dd className="text-right text-[var(--term-text-bright)]">
                      {value}
                    </dd>
                  </div>
                ))}
              </dl>
              <ul className="space-y-1 text-[11px] text-[var(--term-text-muted)]">
                {displayedQuality.notes.map((note) => (
                  <li key={note}>• {note}</li>
                ))}
              </ul>
              <p className="text-[11px] text-[var(--term-text-dim)]">
                Track metadata: {track?.title} — {track?.author}
                {track?.album ? ` — ${track.album}` : ''}
              </p>
            </>
          )}
        </div>
      </details>
    </div>
  );
}
