// AURORA_PATCH: AppShell v6 - Local-first desktop shell
'use client';

import { useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import { TitleBar } from './TitleBar';
import { Sidebar } from './Sidebar';
import { Player } from './Player';
import { ThemeInjector } from './ThemeInjector';
import { PluginRuntime } from './PluginRuntime';
import { ToastHost } from './ToastHost';
import { StartupFiles } from './StartupFiles';
import { OnboardingModal } from './OnboardingModal';
import { ChangelogManager } from './ChangelogModal';
import { DependencyInstallerModal } from './DependencyInstallerModal';
import { DownloadQueueBar } from './DownloadQueueBar';
import { cn } from '@/lib/utils';
import { useSettingsStore } from '@/store/useSettingsStore';
import { useToastStore } from '@/store/useToastStore';
import { applyTitleBarMode, type TitleBarMode } from '@/lib/windowDecorations';
import { getCurrentWindow } from '@tauri-apps/api/window';

const mobileNav = [
  { href: '/', label: 'Home' },
  { href: '/search', label: 'Search' },
  { href: '/library', label: 'Library' },
  { href: '/playlists', label: 'Playlists' },
  { href: '/marketplace', label: 'Marketplace' },
  { href: '/settings', label: 'Settings' },
];

export function AppShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const titleBarMode = useSettingsStore((state) => state.titleBarMode);
  const uiMode = useSettingsStore((state) => state.uiMode);
  const onboardingOpen = useSettingsStore((state) => state.onboardingOpen);
  const setTitleBarMode = useSettingsStore((state) => state.setTitleBarMode);
  const showToast = useToastStore((state) => state.showToast);
  const lastAppliedMode = useRef<TitleBarMode>('custom');
  const [appliedTitleBarMode, setAppliedTitleBarMode] =
    useState<TitleBarMode | null>(() =>
      titleBarMode === 'custom' ? 'custom' : null
    );
  const [windowState, setWindowState] = useState({
    maximized: false,
    fullscreen: false,
  });

  useEffect(() => {
    let active = true;
    applyTitleBarMode(titleBarMode)
      .then(() => {
        lastAppliedMode.current = titleBarMode;
        if (active) setAppliedTitleBarMode(titleBarMode);
      })
      .catch((error) => {
        if (!active) return;
        setTitleBarMode(lastAppliedMode.current);
        showToast(
          `Could not apply ${titleBarMode} title bar: ${
            error instanceof Error ? error.message : String(error)
          }`
        );
      });

    return () => {
      active = false;
    };
  }, [setTitleBarMode, showToast, titleBarMode]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    const appWindow = getCurrentWindow();
    const updateWindowState = () => {
      Promise.all([appWindow.isMaximized(), appWindow.isFullscreen()])
        .then(([maximized, fullscreen]) => {
          if (!active) return;
          setWindowState((current) =>
            current.maximized === maximized && current.fullscreen === fullscreen
              ? current
              : { maximized, fullscreen }
          );
        })
        .catch(() => {});
    };
    updateWindowState();
    appWindow
      .onResized(updateWindowState)
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch(() => {});
    window.addEventListener('resize', updateWindowState);
    document.addEventListener('fullscreenchange', updateWindowState);
    return () => {
      active = false;
      if (unlisten) unlisten();
      window.removeEventListener('resize', updateWindowState);
      document.removeEventListener('fullscreenchange', updateWindowState);
    };
  }, []);

  return (
    <div
      data-window-maximized={windowState.maximized ? 'true' : 'false'}
      data-window-fullscreen={windowState.fullscreen ? 'true' : 'false'}
      data-window-frame={titleBarMode === 'custom' ? 'custom' : 'native'}
      className={cn(
        'app-root flex flex-col text-[var(--term-text)] font-mono selection:bg-[var(--term-selection-bg)] selection:text-[var(--term-selection-text)]',
        uiMode === 'glass' ? 'h-dvh overflow-hidden' : 'min-h-dvh'
      )}
    >
      {titleBarMode === 'custom' && appliedTitleBarMode === 'custom' && (
        <TitleBar />
      )}

      <div className={cn('flex flex-1 min-w-0', uiMode === 'glass' && 'min-h-0')}>
        <Sidebar />

        <div
          className={cn(
            'flex-1 flex flex-col min-w-0',
            uiMode === 'glass' && 'min-h-0'
          )}
        >
          {/* Mobile Nav Bar */}
          <nav className="md:hidden border-b border-[var(--term-border)] bg-[var(--term-bg-input)] px-2 py-1.5 flex items-center gap-1 overflow-x-auto text-xs">
            {mobileNav.map(({ href, label }) => {
              const isActive =
                href === '/' ? pathname === '/' : pathname.startsWith(href);
              return (
                <Link
                  key={href}
                  href={href}
                  className={cn(
                    'px-2.5 py-1 border whitespace-nowrap text-xs transition-none',
                    isActive
                      ? 'border-[var(--term-border-bright)] bg-[var(--term-invert-bg)] text-[var(--term-invert-text)] font-semibold'
                      : 'border-transparent text-[var(--term-text-muted)] hover:border-[var(--term-border)]'
                  )}
                >
                  {label}
                </Link>
              );
            })}
          </nav>

          {/* Main Workspace */}
          <main
            className={cn(
              'app-main flex-1 min-w-0 max-w-full overflow-x-hidden',
              uiMode === 'glass' && 'min-h-0 overflow-y-auto'
            )}
          >
            {children}
          </main>

          {uiMode === 'glass' && <Player />}
        </div>
      </div>

      {uiMode !== 'glass' && <Player />}
      <DownloadQueueBar />
      <ThemeInjector />
      <PluginRuntime />
      <ToastHost />
      <StartupFiles />
      {onboardingOpen && <OnboardingModal />}
      <ChangelogManager />
      <DependencyInstallerModal />
    </div>
  );
}
