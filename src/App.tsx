import { lazy, Suspense } from 'react';
import { HashRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AppShell } from '@/components/AppShell';
import HomePage from '@/pages/HomePage';

const LibraryPage = lazy(() => import('@/pages/LibraryPage'));
const PlaylistsPage = lazy(() => import('@/pages/PlaylistsPage'));
const SearchPage = lazy(() => import('@/pages/SearchPage'));
const SettingsPage = lazy(() => import('@/pages/SettingsPage'));
const MarketplacePage = lazy(() => import('@/pages/MarketplacePage'));
const DevelopersPage = lazy(() => import('@/pages/DevelopersPage'));
const TrackPage = lazy(() => import('@/pages/TrackPage'));

function RouteFallback() {
  return (
    <div className="border border-[var(--term-border)] bg-[var(--term-bg-panel)] p-6 text-center font-mono text-xs text-[var(--term-text-muted)]">
      {'[ LOADING ROUTE... ]'}
    </div>
  );
}

export default function App() {
  return (
    <HashRouter>
      <AppShell>
        <Suspense fallback={<RouteFallback />}>
          <Routes>
            <Route path="/" element={<HomePage />} />
            <Route path="/library" element={<LibraryPage />} />
            <Route path="/playlists" element={<PlaylistsPage />} />
            <Route path="/search" element={<SearchPage />} />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/marketplace" element={<MarketplacePage />} />
            <Route path="/developers" element={<DevelopersPage />} />
            <Route path="/track/:id" element={<TrackPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </Suspense>
      </AppShell>
    </HashRouter>
  );
}
