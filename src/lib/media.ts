import { convertFileSrc } from '@tauri-apps/api/core';
import type { Track } from '@/types';
import { isTauri } from './api';

/**
 * Resolves a track to a URL the WebView can play.
 *
 * Local files returned by Rust carry an absolute `filePath`; those are
 * converted to Tauri's asset protocol URL (which supports HTTP range
 * requests, so seeking works). Remote/blob URLs are passed through.
 */
export function trackMediaUrl(track: Track | null | undefined): string {
  if (!track) return '';
  return mediaUrlFromPath(track.filePath, track.url);
}

/**
 * Requests a display-sized image for known thumbnail hosts. Lists only need a
 * 36–40 px image; decoding the original 720p/1080p thumbnail wastes several MB
 * per long list.
 */
export function thumbnailUrl(src: string | null | undefined, size = 128): string {
  if (!src) return '';
  if (src.startsWith('data:') || src.startsWith('blob:')) return src;

  const youtube = src.match(
    /(?:i\.ytimg\.com|img\.youtube\.com)\/vi\/([^/?#]+)\//i
  );
  if (youtube) {
    const variant = size >= 480 ? 'hqdefault' : 'mqdefault';
    return `https://i.ytimg.com/vi/${youtube[1]}/${variant}.jpg`;
  }

  if (/(googleusercontent\.com|ggpht\.com|yt3\.)/i.test(src)) {
    if (/=w\d+-h\d+[^/]*$/.test(src)) {
      return src.replace(
        /=w\d+-h\d+[^/]*$/,
        `=w${size}-h${size}-l90-rj`
      );
    }
    if (/=s\d+[^/]*$/.test(src)) {
      return src.replace(/=s\d+[^/]*$/, `=s${size}`);
    }
  }

  return src;
}

export function mediaUrlFromPath(
  filePath?: string | null,
  fallbackUrl?: string | null
): string {
  if (filePath && isTauri()) {
    try {
      return convertFileSrc(filePath);
    } catch {
      return filePath;
    }
  }
  const url = fallbackUrl ?? '';
  return url;
}

/** True for Tauri asset-protocol URLs (which WebKitGTK cannot feed to media). */
export function isTauriAssetUrl(url: string): boolean {
  return (
    url.startsWith('asset:') ||
    url.startsWith('http://asset.localhost/') ||
    url.startsWith('https://asset.localhost/')
  );
}

/** True for URLs whose response is local and already range-served. */
export function isLocalMediaUrl(url: string): boolean {
  return (
    isTauriAssetUrl(url) ||
    url.startsWith('blob:') ||
    url.startsWith('data:')
  );
}

/**
 * A shareable link for the current desktop route. The app uses a hash router,
 * so the hash must be preserved.
 */
export function shareLink(path: string): string {
  if (typeof window === 'undefined') return path;
  const base = `${window.location.origin}${window.location.pathname}`;
  return `${base}#${path.startsWith('/') ? path : `/${path}`}`;
}
