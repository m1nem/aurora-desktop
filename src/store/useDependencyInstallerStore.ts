import { create } from 'zustand';

interface DependencyInstallerState {
  open: boolean;
  revision: number;
  openInstaller: () => void;
  closeInstaller: () => void;
  bumpRevision: () => void;
}

export const useDependencyInstallerStore = create<DependencyInstallerState>((set) => ({
  open: false,
  revision: 0,
  openInstaller: () => set({ open: true }),
  closeInstaller: () => set((state) => ({ open: false, revision: state.revision + 1 })),
  bumpRevision: () => set((state) => ({ revision: state.revision + 1 })),
}));
