'use client';

import { useEffect, useState } from 'react';
import { Music } from 'lucide-react';
import { cn } from '@/lib/utils';

interface TrackArtProps {
  src?: string;
  alt?: string;
  className?: string;
  iconClassName?: string;
}

/** Safe cover art with a clean theme-tinted glass fallback on error/missing src. */
export function TrackArt({ src, alt = '', className, iconClassName }: TrackArtProps) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  if (!src || failed) {
    return (
      <div
        className={cn(
          'track-art-fallback grid h-full w-full place-items-center',
          className
        )}
        aria-label={alt || 'No cover art'}
      >
        <Music
          className={cn('h-1/2 w-1/2 max-h-6 max-w-6', iconClassName)}
          strokeWidth={1.6}
        />
      </div>
    );
  }

  return (
    // eslint-disable-next-line @next/next/no-img-element
    <img
      src={src}
      alt={alt}
      loading="lazy"
      decoding="async"
      onError={() => setFailed(true)}
      className={className}
    />
  );
}
