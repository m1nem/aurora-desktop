import { create } from 'zustand';
import { apiDownloadTrack } from '@/lib/api';
import {
  addQueueItem,
  removeQueueItem,
  runQueueInOrder,
} from '@/lib/downloadQueue';
import { usePlayerStore } from '@/store/usePlayerStore';
import type { SearchResult, Track } from '@/types';

export type DownloadJobStatus =
  | 'pending'
  | 'downloading'
  | 'completed'
  | 'failed';

export interface DownloadJob {
  status: DownloadJobStatus;
  error?: string;
}

interface DownloadQueueState {
  selectedItems: SearchResult[];
  jobs: Record<string, DownloadJob>;
  isBusy: boolean;
  isQueueRunning: boolean;
  cancelRequested: boolean;
  currentItemId: string | null;
  queueStatus: 'idle' | 'completed' | 'cancelled';
  addSelection: (item: SearchResult) => void;
  removeSelection: (id: string) => void;
  clearSelection: () => void;
  cancelQueue: () => void;
  runQueue: (failedOnly?: boolean) => Promise<void>;
  downloadSingle: (item: SearchResult) => Promise<Track>;
}

async function downloadAndInsert(item: SearchResult): Promise<Track> {
  const result = await apiDownloadTrack(item, true);
  const player = usePlayerStore.getState();
  if (player.tracks.some((track) => track.id === result.track.id)) {
    player.updateTrack(result.track.id, result.track);
  } else {
    player.addTrack(result.track);
  }
  return result.track;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export const useDownloadQueueStore = create<DownloadQueueState>((set, get) => ({
  selectedItems: [],
  jobs: {},
  isBusy: false,
  isQueueRunning: false,
  cancelRequested: false,
  currentItemId: null,
  queueStatus: 'idle',

  addSelection: (item) =>
    set((state) => {
      const selectedItems = addQueueItem(state.selectedItems, item);
      if (selectedItems === state.selectedItems) return state;
      return {
        selectedItems,
        jobs: {
          ...state.jobs,
          [item.id]: state.jobs[item.id] ?? { status: 'pending' },
        },
        queueStatus: 'idle',
      };
    }),

  removeSelection: (id) =>
    set((state) => {
      if (state.isBusy) return state;
      const selectedItems = removeQueueItem(state.selectedItems, id);
      const jobs = { ...state.jobs };
      delete jobs[id];
      return { selectedItems, jobs };
    }),

  clearSelection: () =>
    set((state) =>
      state.isBusy
        ? state
        : {
            selectedItems: [],
            jobs: {},
            cancelRequested: false,
            currentItemId: null,
            queueStatus: 'idle',
          }
    ),

  cancelQueue: () =>
    set((state) =>
      state.isQueueRunning ? { cancelRequested: true } : state
    ),

  runQueue: async (failedOnly = false) => {
    const state = get();
    if (state.isBusy) return;
    const items = state.selectedItems.filter((item) => {
      const status = state.jobs[item.id]?.status ?? 'pending';
      return failedOnly
        ? status === 'failed'
        : status !== 'completed' && status !== 'downloading';
    });
    if (items.length === 0) return;

    set({
      isBusy: true,
      isQueueRunning: true,
      cancelRequested: false,
      currentItemId: null,
      queueStatus: 'idle',
    });

    try {
      const result = await runQueueInOrder(items, {
        shouldCancel: () => get().cancelRequested,
        onStart: (item) =>
          set((current) => ({
            currentItemId: item.id,
            jobs: {
              ...current.jobs,
              [item.id]: { status: 'downloading' },
            },
          })),
        download: downloadAndInsert,
        onComplete: (item) =>
          set((current) => ({
            jobs: {
              ...current.jobs,
              [item.id]: { status: 'completed' },
            },
          })),
        onFailure: (item, error) =>
          set((current) => ({
            jobs: {
              ...current.jobs,
              [item.id]: {
                status: 'failed',
                error: errorMessage(error),
              },
            },
          })),
      });

      set({
        isBusy: false,
        isQueueRunning: false,
        cancelRequested: false,
        currentItemId: null,
        queueStatus: result.cancelled ? 'cancelled' : 'completed',
      });
    } catch (error) {
      set({
        isBusy: false,
        isQueueRunning: false,
        cancelRequested: false,
        currentItemId: null,
        queueStatus: 'completed',
      });
      throw error;
    }
  },

  downloadSingle: async (item) => {
    if (get().isBusy) {
      throw new Error('Another download is already in progress.');
    }
    set({ isBusy: true, currentItemId: item.id });
    try {
      const track = await downloadAndInsert(item);
      set((state) =>
        state.selectedItems.some((selected) => selected.id === item.id)
          ? {
              jobs: { ...state.jobs, [item.id]: { status: 'completed' } },
            }
          : state
      );
      return track;
    } catch (error) {
      set((state) =>
        state.selectedItems.some((selected) => selected.id === item.id)
          ? {
              jobs: {
                ...state.jobs,
                [item.id]: {
                  status: 'failed',
                  error: errorMessage(error),
                },
              },
            }
          : state
      );
      throw error;
    } finally {
      set({ isBusy: false, currentItemId: null });
    }
  },
}));
