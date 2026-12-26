'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  Check,
  Copy,
  Download,
  RefreshCw,
  TerminalSquare,
  X,
  AlertTriangle,
  Package,
} from 'lucide-react';
import {
  apiDependencyInstallPlan,
  apiInstallDependencies,
  type DependencyInstallPlan,
  type YtDlpStatus,
} from '@/lib/api';
import { useDependencyInstallerStore } from '@/store/useDependencyInstallerStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useToastStore } from '@/store/useToastStore';
import { cn } from '@/lib/utils';

const SOURCE_LABELS: Record<string, string> = {
  env: 'Environment',
  managed: 'Managed',
  path: 'System PATH',
  winget: 'WinGet',
  homebrew: 'Homebrew',
  system: 'System',
  'python-module': 'Python module',
};

function sourceLabel(source: string | null | undefined): string {
  if (!source) return 'Missing';
  return SOURCE_LABELS[source] ?? source;
}

function osLabel(os: string | undefined): string {
  if (os === 'windows') return 'Windows';
  if (os === 'macos') return 'macOS';
  if (os === 'linux') return 'Linux';
  return os ?? 'Unknown OS';
}

export function DependencyInstallerModal() {
  const open = useDependencyInstallerStore((s) => s.open);
  const closeInstaller = useDependencyInstallerStore((s) => s.closeInstaller);
  const bumpRevision = useDependencyInstallerStore((s) => s.bumpRevision);
  const glass = useSettingsStore((s) => s.uiMode) === 'glass';
  const showToast = useToastStore((s) => s.showToast);

  const [plan, setPlan] = useState<DependencyInstallPlan | null>(null);
  const [status, setStatus] = useState<YtDlpStatus | null>(null);
  const [method, setMethod] = useState<string>('managed');
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [logs, setLogs] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const logRef = useRef<HTMLPreElement>(null);

  const refresh = async (preferred?: string) => {
    setLoading(true);
    setError(null);
    try {
      const result = await apiDependencyInstallPlan();
      setPlan(result.plan);
      setStatus(result.status);
      setMethod((current) => {
        const wanted = preferred ?? current;
        const exists = result.plan.methods.find(
          (item) => item.id === wanted && item.available
        );
        if (exists) return wanted;
        const recommended = result.plan.methods.find(
          (item) => item.id === result.plan.recommended && item.available
        );
        return recommended?.id ?? result.plan.methods.find((item) => item.available)?.id ?? 'managed';
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    setLogs([]);
    setError(null);
    setMethod('managed');
    void refresh();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<{ line: string }>('ytdlp-install-progress', (event) => {
      if (disposed) return;
      const line = event.payload?.line;
      if (!line) return;
      setLogs((prev) => [...prev.slice(-249), line]);
      requestAnimationFrame(() => {
        const el = logRef.current;
        if (el) el.scrollTop = el.scrollHeight;
      });
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, [open]);

  const selected = useMemo(
    () => plan?.methods.find((item) => item.id === method) ?? null,
    [plan, method]
  );

  if (!open) return null;

  const close = () => {
    if (busy) return;
    closeInstaller();
  };

  const install = async () => {
    if (!selected || busy) return;
    setBusy(true);
    setError(null);
    setLogs([]);
    try {
      const result = await apiInstallDependencies(selected.id);
      setStatus(result.status);
      setPlan(result.plan);
      bumpRevision();
      showToast('Dependencies installed and detected.');
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      bumpRevision();
      await refresh(selected.id);
    } finally {
      setBusy(false);
    }
  };

  const copyManual = async () => {
    const commands = selected?.commands.join('\n') ?? '';
    if (!commands) return;
    try {
      await navigator.clipboard.writeText(commands);
      setCopied(true);
      showToast('Manual commands copied to clipboard.');
      setTimeout(() => setCopied(false), 1800);
    } catch {
      showToast('Could not copy. Select the commands manually.');
    }
  };

  const ytdlpReady = Boolean(status?.available);
  const ffmpegReady = Boolean(status?.ffmpegAvailable);

  return (
    <div
      className={cn(
        'fixed inset-0 z-[1150] flex items-start justify-center overflow-y-auto p-3 sm:p-6',
        glass ? 'glass-modal-backdrop' : 'bg-black/70'
      )}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="dependency-installer-title"
        onKeyDown={(event) => {
          if (event.key === 'Escape') close();
        }}
        className={cn(
          'mt-4 flex max-h-[calc(100vh-48px)] w-full max-w-2xl flex-col overflow-hidden font-mono text-xs',
          glass
            ? 'glass-modal-panel'
            : 'border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)]'
        )}
      >
        <header className="glass-modal-header flex shrink-0 items-start justify-between gap-3 border-b border-[var(--term-border)] p-4 sm:px-6">
          <div className="min-w-0">
            <div className={glass ? 'text-[11px] text-[var(--glass-text-muted)]' : 'text-[10px] uppercase tracking-[0.25em] text-[var(--term-text-dim)]'}>
              {glass ? 'YouTube Downloader · Dependencies' : 'AuroraMP / Marketplace / Plugins / yt-dlp'}
            </div>
            <h2
              id="dependency-installer-title"
              className={cn(
                'mt-0.5 flex items-center gap-2',
                glass
                  ? 'glass-modal-title text-base font-semibold text-[var(--glass-text)]'
                  : 'mt-1 text-sm font-semibold text-[var(--term-text-bright)]'
              )}
            >
              <Package className="h-4 w-4" />
              Install Dependencies
            </h2>
          </div>
          <button
            type="button"
            onClick={close}
            disabled={busy}
            aria-label="Close dependency installer"
            className={glass ? 'glass-modal-close disabled:opacity-40' : 'border border-[var(--term-border)] px-2 py-1 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)] disabled:opacity-40'}
          >
            {glass ? <X className="h-4 w-4" /> : '[ CLOSE ]'}
          </button>
        </header>

        <div className="glass-modal-body min-h-0 flex-1 space-y-4 overflow-y-auto p-4 sm:px-6 sm:py-5">
          <div className="flex flex-wrap items-center gap-2">
            <span className={glass ? 'glass-pill px-3 py-1 text-[11px] text-[var(--glass-text-muted)]' : 'border border-[var(--term-border)] px-2 py-1 text-[10px] text-[var(--term-text-muted)]'}>
              {osLabel(plan?.os)} · {plan?.arch ?? '…'}
            </span>
            {plan && (
              <span className={glass ? 'glass-pill px-3 py-1 text-[11px] text-[var(--glass-accent)]' : 'border border-[var(--term-border-bright)] px-2 py-1 text-[10px] text-[var(--term-border-bright)]'}>
                Recommended: {plan.methods.find((item) => item.id === plan.recommended)?.label ?? plan.recommended}
              </span>
            )}
            <span className={cn('inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px]', ytdlpReady ? 'bg-emerald-500/15 text-emerald-300' : 'bg-red-500/15 text-red-300')}>
              yt-dlp: {ytdlpReady ? `${sourceLabel(status?.source)}${status?.version ? ` · ${status.version}` : ''}` : 'Missing'}
            </span>
            <span className={cn('inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px]', ffmpegReady ? 'bg-emerald-500/15 text-emerald-300' : 'bg-red-500/15 text-red-300')}>
              ffmpeg: {ffmpegReady ? `${sourceLabel(status?.ffmpegSource)}${status?.ffmpegVersion ? ` · ${status.ffmpegVersion}` : ''}` : 'Missing'}
            </span>
          </div>

          {loading && !plan && (
            <div className="space-y-2">
              <div className="glass-skeleton w-3/4" />
              <div className="glass-skeleton w-1/2" />
            </div>
          )}

          {plan && (
            <>
              <label className="block space-y-1.5">
                <span className={glass ? 'block text-[11px] font-medium text-[var(--glass-text-muted)]' : 'block text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]'}>
                  Installation method
                </span>
                <select
                  value={method}
                  onChange={(event) => setMethod(event.currentTarget.value)}
                  disabled={busy}
                  className={cn(
                    'w-full border border-[var(--term-border)] bg-[var(--term-bg-input)] text-[var(--term-text-bright)]',
                    glass
                      ? 'glass-select h-11 rounded-full px-4 text-[13px]'
                      : 'h-10 px-3 text-xs'
                  )}
                >
                  {plan.methods.map((item) => (
                    <option key={item.id} value={item.id} disabled={!item.available && item.id !== 'pip'}>
                      {item.label}
                      {item.recommended ? ' (Recommended)' : ''}
                      {!item.available ? ' (Unavailable)' : ''}
                    </option>
                  ))}
                </select>
              </label>

              {selected && (
                <div className={glass ? 'glass-info-banner space-y-2' : 'border border-[var(--term-border)] bg-[var(--term-bg-input)] p-3 space-y-2'}>
                  <p className={glass ? 'text-[12px] leading-relaxed text-[var(--glass-text-muted)]' : 'text-[11px] leading-relaxed text-[var(--term-text-muted)]'}>
                    {selected.description}
                  </p>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {selected.installs.map((item) => (
                      <span key={item} className={glass ? 'glass-pill px-2 py-0.5 text-[10px]' : 'border border-[var(--term-border)] px-1.5 py-0.5 text-[10px]'}>
                        {item}
                      </span>
                    ))}
                    <span className="text-[10px] text-[var(--term-text-dim)]">
                      Destination: {plan.binDir}
                    </span>
                  </div>
                  <div className="space-y-1">
                    <span className="text-[10px] font-medium text-[var(--term-text-dim)]">
                      {glass ? 'Will run' : 'COMMANDS:'}
                    </span>
                    {selected.commands.map((command) => (
                      <code
                        key={command}
                        className="block break-all rounded-lg bg-[var(--term-bg-input)] px-2 py-1 text-[10px] text-[var(--term-border-bright)]"
                      >
                        {command}
                      </code>
                    ))}
                  </div>
                </div>
              )}

              {error && (
                <div className="space-y-2 rounded-xl border border-red-500/40 bg-red-500/10 p-3 text-[11px] leading-relaxed text-red-200">
                  <div className="flex items-start gap-2">
                    <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                    <span className="break-words">{error}</span>
                  </div>
                  {selected && selected.commands.length > 0 && (
                    <button
                      type="button"
                      onClick={() => void copyManual()}
                      className={glass ? 'glass-pill-btn !py-1.5 text-[11px]' : 'inline-flex items-center gap-1.5 border border-red-400/50 px-2 py-1 text-[10px] text-red-200'}
                    >
                      {copied ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                      {glass ? (copied ? 'Copied' : 'Copy manual commands') : copied ? '[ COPIED ]' : '[ COPY MANUAL COMMANDS ]'}
                    </button>
                  )}
                </div>
              )}

              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className={glass ? 'text-[11px] font-medium text-[var(--glass-text-muted)]' : 'text-[10px] uppercase tracking-wide text-[var(--term-text-dim)]'}>
                    Progress log
                  </span>
                  {logs.length > 0 && (
                    <button
                      type="button"
                      onClick={() => setLogs([])}
                      className="text-[10px] text-[var(--term-text-dim)] hover:text-[var(--term-text-bright)]"
                    >
                      {glass ? 'Clear' : '[ CLEAR ]'}
                    </button>
                  )}
                </div>
                <pre
                  ref={logRef}
                  className="max-h-40 min-h-24 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-[var(--term-border)] bg-[var(--term-bg-input)] p-3 text-[10px] leading-relaxed text-[var(--term-text-muted)]"
                >
                  {logs.length > 0
                    ? logs.join('\n')
                    : glass
                      ? 'Installation output will appear here.'
                      : '[ READY ] Select a method and run Install Dependencies.'}
                </pre>
              </div>
            </>
          )}

          {error && !plan && (
            <div className="rounded-xl border border-red-500/40 bg-red-500/10 p-3 text-[11px] text-red-200">
              {error}
            </div>
          )}
        </div>

        <footer className="glass-modal-footer flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-[var(--term-border)] p-4 sm:px-6">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void refresh(method)}
              disabled={loading || busy}
              className={glass ? 'glass-pill-btn disabled:opacity-40' : 'inline-flex items-center gap-1.5 border border-[var(--term-border)] px-3 py-1.5 text-[11px] text-[var(--term-text-muted)] disabled:opacity-40'}
            >
              <RefreshCw className={cn('h-3.5 w-3.5', loading && 'animate-spin')} />
              {glass ? 'Re-check' : '[ RE-CHECK ]'}
            </button>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={close}
              disabled={busy}
              className={glass ? 'glass-pill-btn disabled:opacity-40' : 'border border-[var(--term-border)] px-3 py-1.5 text-[11px] text-[var(--term-text-muted)] disabled:opacity-40'}
            >
              {glass ? 'Close' : '[ CLOSE ]'}
            </button>
            <button
              type="button"
              onClick={() => void install()}
              disabled={busy || loading || !selected}
              className={glass ? 'glass-pill-btn glass-pill-btn-primary disabled:opacity-40' : 'inline-flex items-center gap-1.5 border border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] px-3 py-1.5 text-[11px] font-semibold text-[var(--term-invert-text)] disabled:opacity-40'}
            >
              {busy ? (
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Download className="h-3.5 w-3.5" />
              )}
              {glass
                ? busy
                  ? 'Installing…'
                  : 'Install Dependencies'
                : busy
                  ? '[ INSTALLING... ]'
                  : '[ INSTALL DEPENDENCIES ]'}
            </button>
          </div>
        </footer>
      </section>
    </div>
  );
}
