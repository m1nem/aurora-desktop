'use client';

import { useEffect, useRef, useState } from 'react';
import { X, ExternalLink, Check } from 'lucide-react';
import { AuroraLogo } from './AuroraLogo';
import { APP_VERSION, GITHUB_URL, RELEASES_URL } from '@/lib/appInfo';
import {
  compareVersions,
  fetchChangelog,
  type ChangelogResult,
} from '@/lib/changelog';
import { openExternalUrl } from '@/lib/externalLink';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useChangelogStore } from '@/store/useChangelogStore';

function versionLabel(value: string | null): string {
  if (!value) return '';
  return value.startsWith('v') ? value : `v${value}`;
}

export function ChangelogManager() {
  const onboardingOpen = useSettingsStore((s) => s.onboardingOpen);
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';
  const lastSeenVersion = useSettingsStore((s) => s.lastSeenVersion);
  const setLastSeenVersion = useSettingsStore((s) => s.setLastSeenVersion);
  const open = useChangelogStore((s) => s.open);
  const unread = useChangelogStore((s) => s.unread);
  const openChangelog = useChangelogStore((s) => s.openChangelog);
  const setUnread = useChangelogStore((s) => s.setUnread);
  const autoOpenedRef = useRef(false);
  const [result, setResult] = useState<ChangelogResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [requestNonce, setRequestNonce] = useState(0);

  const pendingVersion =
    lastSeenVersion && compareVersions(lastSeenVersion, APP_VERSION) < 0
      ? lastSeenVersion
      : null;

  // New installs silently record the current version. Upgrading users get the
  // What's New dialog once, after onboarding is no longer blocking.
  useEffect(() => {
    if (onboardingOpen) return;
    if (!lastSeenVersion) {
      setLastSeenVersion(APP_VERSION);
      return;
    }
    if (compareVersions(lastSeenVersion, APP_VERSION) < 0) {
      setUnread(true);
      if (!autoOpenedRef.current) {
        autoOpenedRef.current = true;
        openChangelog();
      }
    } else if (unread && compareVersions(lastSeenVersion, APP_VERSION) >= 0) {
      setUnread(false);
    }
  }, [lastSeenVersion, onboardingOpen, openChangelog, setLastSeenVersion, setUnread, unread]);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setLoading(true);
    setResult(null);
    fetchChangelog(pendingVersion, APP_VERSION)
      .then((next) => {
        if (!cancelled) setResult(next);
      })
      .catch(() => {
        if (cancelled) return;
        const fallbackUrl = pendingVersion
          ? `${GITHUB_URL}/compare/${encodeURIComponent(versionLabel(pendingVersion))}...${encodeURIComponent(versionLabel(APP_VERSION))}`
          : RELEASES_URL;
        setResult({
          ok: false,
          bullets: [],
          source: null,
          fromTag: pendingVersion ? versionLabel(pendingVersion) : null,
          toTag: versionLabel(APP_VERSION),
          rangeLabel: pendingVersion
            ? `${versionLabel(pendingVersion)} → ${versionLabel(APP_VERSION)}`
            : 'Latest release notes',
          url: fallbackUrl,
          compareUrl: fallbackUrl,
          failure: 'offline',
          fetchedAt: Date.now(),
        });
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, pendingVersion, requestNonce]);

  if (!open) return null;

  const dismiss = () => {
    useChangelogStore.getState().closeChangelog();
    setUnread(false);
    if (pendingVersion && compareVersions(pendingVersion, APP_VERSION) < 0) {
      setLastSeenVersion(APP_VERSION);
    }
  };

  const rangeLabel = result?.rangeLabel ?? (
    pendingVersion
      ? `${versionLabel(pendingVersion)} → ${versionLabel(APP_VERSION)}`
      : 'Latest release notes'
  );
  const externalUrl =
    result?.ok
      ? result.url
      : result?.compareUrl ??
        (pendingVersion
          ? `${GITHUB_URL}/compare/${encodeURIComponent(versionLabel(pendingVersion))}...${encodeURIComponent(versionLabel(APP_VERSION))}`
          : RELEASES_URL);
  const unpublished = Boolean(result && !result.ok && result.failure === 'unpublished');
  const githubLabel = glass
    ? unpublished
      ? 'Open GitHub Releases'
      : pendingVersion
        ? 'View on GitHub'
        : 'Open GitHub Releases'
    : unpublished
      ? '[ OPEN GITHUB RELEASES ]'
      : '[ VIEW ON GITHUB ]';
  const targetUrl = unpublished ? RELEASES_URL : externalUrl;
  const secondaryBtn = glass
    ? 'glass-pill-btn'
    : 'inline-flex items-center gap-1.5 border border-[var(--term-border)] px-3 py-1.5 text-[11px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]';
  const primaryBtn = glass
    ? 'glass-pill-btn glass-pill-btn-primary'
    : 'inline-flex items-center gap-1.5 border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] px-3 py-1.5 text-[11px] font-semibold text-[var(--term-invert-text)]';

  return (
    <div
      className="glass-modal-backdrop fixed inset-0 z-[1100] flex items-center justify-center overflow-hidden bg-black/75 p-3 sm:p-6"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) dismiss();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="changelog-title"
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.stopPropagation();
            dismiss();
          }
        }}
        tabIndex={-1}
        className="glass-modal-panel flex max-h-[calc(100vh-48px)] w-full max-w-[640px] flex-col overflow-hidden border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)] font-mono text-xs shadow-2xl outline-none"
      >
        <header className="glass-modal-header flex shrink-0 items-start justify-between gap-4 border-b border-[var(--term-border)] p-4 sm:px-6 sm:py-5">
          <div className="flex min-w-0 items-center gap-3">
            <AuroraLogo
              variant="tile"
              className="h-10 w-10 text-[var(--term-border-bright)]"
            />
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h1
                  id="changelog-title"
                  className="glass-modal-title text-base font-semibold text-[var(--term-text-bright)] outline-none sm:text-lg"
                >
                  What&apos;s New in {versionLabel(APP_VERSION)}
                </h1>
              </div>
              <span className="glass-pill mt-2 inline-flex text-[10px] font-medium text-[var(--term-text-muted)]">
                {rangeLabel}
              </span>
            </div>
          </div>
          <button
            type="button"
            onClick={dismiss}
            className="glass-modal-close rounded-full border border-[var(--term-border)] p-1.5 text-[var(--term-text-muted)] hover:text-[var(--term-text-bright)]"
            aria-label="Close What's New"
          >
            <X className="h-4 w-4" />
          </button>
        </header>

        <div className="glass-modal-body min-h-0 flex-1 overflow-y-auto p-4 sm:px-6 sm:py-5">
          {loading && (
            <div className="space-y-3" aria-label="Loading changelog" role="status">
              {[92, 78, 86, 64, 74].map((width, index) => (
                <div key={index} className="glass-skeleton" style={{ width: `${width}%` }} />
              ))}
            </div>
          )}

          {!loading && result?.ok && result.bullets.length > 0 && (
            <ul className="space-y-2.5">
              {result.bullets.map((bullet, index) => (
                <li key={`${index}-${bullet}`} className="flex items-start gap-2.5 text-[13px] leading-relaxed text-[var(--term-text)]">
                  <span
                    aria-hidden
                    className="mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--term-border-bright)] shadow-[0_0_8px_var(--glass-accent-glow)]"
                  />
                  <span className="min-w-0 break-words">{bullet}</span>
                </li>
              ))}
            </ul>
          )}

          {!loading && result && !result.ok && (
            <div className="glass-info-banner space-y-2 text-[12px] leading-relaxed">
              <p className="font-medium text-[var(--term-text-bright)]">
                {result.failure === 'unpublished'
                  ? `Release notes for ${versionLabel(APP_VERSION)} aren't published yet.`
                  : result.failure === 'offline'
                    ? "Couldn't reach GitHub right now."
                    : 'Changelog notes are unavailable right now.'}
              </p>
              <p className="opacity-80">
                {result.failure === 'unpublished'
                  ? 'Once the release tag is pushed, the notes will appear here automatically. You can compare the range on GitHub meanwhile.'
                  : 'Check your connection and try again later. You can still view releases and commit history on GitHub.'}
              </p>
            </div>
          )}

          {!loading && result && result.ok && result.bullets.length === 0 && (
            <div className="glass-info-banner text-[12px]">
              No notable changes were listed for this range.
            </div>
          )}
        </div>

        <footer className="glass-modal-footer flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-[var(--term-border)] p-4 sm:px-6">
          <button
            type="button"
            onClick={() => void openExternalUrl(targetUrl)}
            className={secondaryBtn}
          >
            <ExternalLink className="h-3.5 w-3.5" />
            {githubLabel}
          </button>
          <button
            type="button"
            onClick={dismiss}
            className={primaryBtn}
          >
            <Check className="h-3.5 w-3.5" />
            {glass ? 'Got it' : '[ GOT IT ]'}
          </button>
        </footer>
      </section>
    </div>
  );
}
