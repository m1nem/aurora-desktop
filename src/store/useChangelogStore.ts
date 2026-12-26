import { create } from 'zustand';

interface ChangelogState {
  open: boolean;
  unread: boolean;
  setOpen: (open: boolean) => void;
  openChangelog: () => void;
  closeChangelog: () => void;
  setUnread: (unread: boolean) => void;
}

export const useChangelogStore = create<ChangelogState>((set) => ({
  open: false,
  unread: false,
  setOpen: (open) => set({ open }),
  openChangelog: () => set({ open: true }),
  closeChangelog: () => set({ open: false }),
  setUnread: (unread) => set({ unread }),
}));
