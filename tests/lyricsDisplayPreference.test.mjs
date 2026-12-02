import assert from 'node:assert/strict';
import test from 'node:test';
import { createJSONStorage, persist } from 'zustand/middleware';
import { createStore } from 'zustand/vanilla';
import { completeOnboardingState } from '../src/lib/onboardingState.js';
import { lyricsDisplayModeFromPersistence } from '../src/lib/lyricsDisplayPreference.js';

function createPreferenceStore(storage) {
  return createStore(
    persist(
      (set) => ({
        lyricsDisplayMode: 'original',
        setLyricsDisplayMode: (lyricsDisplayMode) => set({ lyricsDisplayMode }),
      }),
      {
        name: 'lyrics-display-preference-test',
        storage: createJSONStorage(() => storage),
        merge: (persisted, current) => ({
          ...current,
          ...persisted,
          lyricsDisplayMode: lyricsDisplayModeFromPersistence(
            persisted?.lyricsDisplayMode
          ),
        }),
      }
    )
  );
}

test('restores Original and Romanized from persisted global settings', () => {
  assert.equal(lyricsDisplayModeFromPersistence(undefined), 'original');
  assert.equal(lyricsDisplayModeFromPersistence('original'), 'original');
  assert.equal(lyricsDisplayModeFromPersistence('romanized'), 'romanized');
  assert.equal(lyricsDisplayModeFromPersistence('invalid'), 'original');
});

test('both display choices survive Zustand persistence rehydration', () => {
  for (const mode of ['original', 'romanized']) {
    let serialized = null;
    const storage = {
      getItem: () => serialized,
      setItem: (_key, value) => {
        serialized = value;
      },
      removeItem: () => {
        serialized = null;
      },
    };
    const firstLaunch = createPreferenceStore(storage);
    firstLaunch.getState().setLyricsDisplayMode(mode);

    const restarted = createPreferenceStore(storage);
    assert.equal(restarted.getState().lyricsDisplayMode, mode);
  }
});

test('onboarding completion leaves the global lyrics display choice untouched', () => {
  const persistedSettings = {
    lyricsDisplayMode: 'romanized',
    ...completeOnboardingState(),
  };
  assert.equal(persistedSettings.onboardingCompleted, true);
  assert.equal(
    lyricsDisplayModeFromPersistence(persistedSettings.lyricsDisplayMode),
    'romanized'
  );
});
