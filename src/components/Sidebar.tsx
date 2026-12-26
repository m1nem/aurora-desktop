// AURORA_PATCH: Sidebar v6 - Local-first standalone desktop navigation
'use client';

import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { useSettingsStore } from '@/store/useSettingsStore';
import { themeById } from '@/lib/themes';
import { AuroraLogo } from './AuroraLogo';
import { APP_VERSION } from '@/lib/appInfo';
import { useChangelogStore } from '@/store/useChangelogStore';
import { cn } from '@/lib/utils';
import {
  House,
  Search,
  Library,
  ListMusic,
  Store,
  Settings,
  Sparkles,
} from 'lucide-react';

const navItems = [
  { href: '/', num: '01', label: 'HOME', title: 'Home', icon: House },
  { href: '/search', num: '02', label: 'SEARCH', title: 'Search', icon: Search },
  { href: '/library', num: '03', label: 'LIBRARY', title: 'Library', icon: Library },
  { href: '/playlists', num: '04', label: 'PLAYLISTS', title: 'Playlists', icon: ListMusic },
  { href: '/marketplace', num: '05', label: 'MARKETPLACE', title: 'Marketplace', icon: Store },
  { href: '/settings', num: '06', label: 'SETTINGS', title: 'Settings', icon: Settings },
];

export function Sidebar() {
  const pathname = usePathname();
  const theme = useSettingsStore((s) => s.theme);
  const uiMode = useSettingsStore((s) => s.uiMode);
  const accentColor = useSettingsStore((s) => s.playerCustomization.accentColor);
  const activeTheme = themeById(theme);
  const openChangelog = useChangelogStore((s) => s.openChangelog);
  const changelogUnread = useChangelogStore((s) => s.unread);

  if (uiMode === 'glass') {
    return (
      <aside className="app-sidebar glass-sidebar hidden md:flex flex-col w-56 shrink-0 select-none self-stretch my-3 ml-3 overflow-y-auto p-3 text-xs justify-between">
        <div>
          <div className="flex items-center gap-2 px-2 pb-4 pt-1">
            <span className="glass-brand-mark grid h-9 w-9 place-items-center rounded-2xl">
              <AuroraLogo className="h-5 w-5" />
            </span>
            <span className="text-sm font-semibold tracking-tight text-[var(--glass-text)]">
              AuroraMP
            </span>
            <span className="glass-pill ml-auto text-[10px] font-medium tabular-nums">
              v{APP_VERSION}
            </span>
          </div>

          <nav className="flex flex-col gap-1">
            {navItems.map(({ href, label, title, icon: Icon }) => {
              const isActive =
                href === '/' ? pathname === '/' : pathname.startsWith(href);
              return (
                <Link
                  key={href}
                  href={href}
                  className={cn(
                    'glass-nav-item flex items-center gap-3 rounded-2xl px-3 py-2.5 text-[13px]',
                    isActive ? 'glass-nav-active' : ''
                  )}
                >
                  <Icon className="h-4 w-4 shrink-0" strokeWidth={1.8} />
                  <span>{title}</span>
                  {isActive && <span className="glass-nav-dot ml-auto" />}
                </Link>
              );
            })}
          </nav>
        </div>

        <div className="mt-4 space-y-2">
          <button
            type="button"
            onClick={openChangelog}
            className="glass-changelog-btn relative flex w-full items-center gap-2 rounded-2xl px-3 py-2.5 text-left text-[12px]"
          >
            <Sparkles className="h-3.5 w-3.5 shrink-0 text-[var(--glass-accent)]" />
            <span className="font-medium text-[var(--glass-text)]">What&apos;s New</span>
            <span className="glass-pill ml-auto px-2 py-0.5 text-[10px] tabular-nums">
              v{APP_VERSION}
            </span>
            {changelogUnread && (
              <span
                className="glass-accent-dot absolute right-2 top-2 h-2 w-2 rounded-full"
                aria-label="Unread changelog available"
              />
            )}
          </button>
          <div className="glass-sidebar-card rounded-2xl p-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[12px] font-medium text-[var(--glass-text)]">
                {activeTheme.name}
              </span>
              <span
                className="glass-accent-dot h-2.5 w-2.5 shrink-0 rounded-full"
                style={{ backgroundColor: accentColor }}
              />
            </div>
            <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2">
              <Link
                href="/marketplace?tab=themes"
                className="glass-pill inline-flex items-center gap-1 text-[11px] font-medium"
              >
                <Sparkles className="h-3 w-3" />
                Customize
              </Link>
              <Link
                href="/developers"
                className="shrink-0 text-[10px] text-[var(--glass-text-muted)] hover:text-[var(--glass-text)]"
              >
                Dev Docs
              </Link>
            </div>
          </div>
        </div>
      </aside>
    );
  }

  return (
    <aside className="app-sidebar hidden md:flex flex-col w-56 shrink-0 border-r border-[var(--term-border)] bg-[var(--term-bg-panel)] p-4 select-none sticky top-9 h-[calc(100dvh-2.25rem)] overflow-y-auto pb-[calc(var(--player-height)+1rem)] font-mono text-xs justify-between">
      <div>
        {/* Brand Header */}
        <div className="pb-3 mb-4 border-b border-[var(--term-border)] flex items-center justify-between">
          <span className="flex items-center gap-2 font-bold text-sm tracking-wide text-[var(--term-text-bright)]">
            <AuroraLogo className="h-5 w-5 text-[var(--term-border-bright)]" />
            <span>
              AURORA<span className="text-[var(--term-border-bright)]">_MP</span>
            </span>
          </span>
          <span className="text-[10px] text-[var(--term-text-dim)]">LOCAL</span>
        </div>

        {/* Clean Navigation */}
        <nav className="flex flex-col space-y-1">
          {navItems.map(({ href, num, label }) => {
            const isActive =
              href === '/' ? pathname === '/' : pathname.startsWith(href);
            return (
              <Link
                key={href}
                href={href}
                className={cn(
                  'flex items-center px-2 py-1.5 transition-none border text-xs',
                  isActive
                    ? 'bg-[var(--term-invert-bg)] text-[var(--term-invert-text)] border-[var(--term-border-bright)] font-semibold'
                    : 'bg-transparent text-[var(--term-text-muted)] border-transparent hover:border-[var(--term-border)] hover:text-[var(--term-text-bright)]'
                )}
              >
                <span className="w-4 select-none font-bold">
                  {isActive ? '>' : ' '}
                </span>
                <span className={isActive ? 'font-semibold' : 'text-[var(--term-text-dim)]'}>
                  {num}
                </span>
                <span className="ml-2 font-medium">{label}</span>
              </Link>
            );
          })}
        </nav>
      </div>

      <div className="space-y-2.5">
        <div className="pt-2 border-t border-[var(--term-border)] flex items-center justify-between gap-2 text-[11px]">
          <span className="text-[var(--term-text-dim)]">Theme:</span>
          <Link
            href="/marketplace?tab=themes"
            className="truncate border border-[var(--term-border)] px-2 py-0.5 text-[10px] text-[var(--term-text-muted)] hover:border-[var(--term-border-bright)] hover:text-[var(--term-text-bright)]"
          >
            {activeTheme.name}
          </Link>
        </div>

        <div className="flex items-center justify-between gap-2 text-[10px]">
          <Link
            href="/marketplace"
            className="text-[var(--term-text-dim)] hover:text-[var(--term-border-bright)]"
          >
            [ CUSTOMIZE ]
          </Link>
          <button
            type="button"
            onClick={openChangelog}
            className="text-[var(--term-text-dim)] hover:text-[var(--term-border-bright)]"
          >
            [ CHANGELOG ]
          </button>
          <Link
            href="/developers"
            className="text-[var(--term-text-dim)] hover:text-[var(--term-border-bright)]"
          >
            [ DEV DOCS ]
          </Link>
        </div>
      </div>
    </aside>
  );
}
