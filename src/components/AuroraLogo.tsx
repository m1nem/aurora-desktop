'use client';

import { cn } from '@/lib/utils';

interface AuroraLogoProps {
  className?: string;
  variant?: 'mark' | 'tile';
  title?: string;
}

/**
 * Canonical AuroraMP emblem. Mathematically mirror-symmetrical chevron + three
 * rounded audio bars. Uses currentColor so it follows the active theme accent
 * in both Liquid Glass and Terminal UI modes.
 */
export function AuroraLogo({
  className,
  variant = 'mark',
  title = 'AuroraMP',
}: AuroraLogoProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 1024 1024"
      role="img"
      aria-label={title}
      className={cn('shrink-0', className)}
    >
      {variant === 'tile' && (
        <>
          <rect
            x="56"
            y="56"
            width="912"
            height="912"
            rx="196"
            fill="#08110c"
          />
          <rect
            x="62"
            y="62"
            width="900"
            height="900"
            rx="190"
            fill="none"
            stroke="currentColor"
            strokeOpacity="0.38"
            strokeWidth="12"
          />
        </>
      )}
      <path
        d="M270 612 L512 282 L754 612"
        fill="none"
        stroke="currentColor"
        strokeWidth="78"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <rect x="384" y="568" width="68" height="124" rx="34" fill="currentColor" />
      <rect x="572" y="568" width="68" height="124" rx="34" fill="currentColor" />
      <rect x="475" y="500" width="74" height="250" rx="37" fill="currentColor" />
    </svg>
  );
}
