'use client';

// AURORA_PATCH: toast host v1
import { useToastStore } from '@/store/useToastStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import { Sparkles, X } from 'lucide-react';

export function ToastHost() {
  const toasts = useToastStore((state) => state.toasts);
  const dismissToast = useToastStore((state) => state.dismissToast);
  const glass = useSettingsStore((state) => state.uiMode) === 'glass';

  if (toasts.length === 0) return null;

  return (
    <div
      className="pointer-events-none fixed right-3 z-[90] flex w-80 max-w-[calc(100vw-1.5rem)] flex-col gap-2 font-mono"
      style={{ bottom: 'calc(var(--player-height) + 1rem)' }}
      aria-live="polite"
      aria-atomic="false"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={glass
            ? 'glass-toast pointer-events-auto flex items-start gap-2.5 rounded-2xl p-3.5 text-[12px] leading-relaxed text-[var(--glass-text)]'
            : 'pointer-events-auto flex items-start gap-2 border border-[var(--term-border-bright)] bg-[var(--term-bg-panel)] p-3 text-[11px] leading-relaxed text-[var(--term-text-bright)]'}
        >
          <span className={glass ? 'mt-0.5 shrink-0 text-[var(--glass-accent)]' : 'shrink-0 text-[var(--term-border-bright)]'}>
            {glass ? <Sparkles className="h-3.5 w-3.5" /> : '[ AURORA ]'}
          </span>
          <span className="min-w-0 flex-1 break-words">{toast.message}</span>
          <button
            type="button"
            onClick={() => dismissToast(toast.id)}
            aria-label="Dismiss notification"
            className={glass ? 'glass-icon-btn !h-6 !w-6' : 'shrink-0 border border-[var(--term-border)] px-1 text-[10px] text-[var(--term-text-dim)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]'}
          >
            {glass ? <X className="h-3 w-3" /> : 'x'}
          </button>
        </div>
      ))}
    </div>
  );
}
