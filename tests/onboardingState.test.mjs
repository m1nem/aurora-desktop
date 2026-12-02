import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  completeOnboardingState,
  onboardingStateFromPersistence,
} from '../src/lib/onboardingState.js';

test('first launch and interrupted onboarding open on rehydration', () => {
  assert.deepEqual(onboardingStateFromPersistence(undefined), {
    onboardingCompleted: false,
    onboardingOpen: true,
  });
  assert.deepEqual(onboardingStateFromPersistence(false), {
    onboardingCompleted: false,
    onboardingOpen: true,
  });
});

test('finish and skip persist completion and prevent automatic reopening', () => {
  const completed = completeOnboardingState();
  assert.deepEqual(completed, {
    onboardingCompleted: true,
    onboardingOpen: false,
  });

  assert.deepEqual(onboardingStateFromPersistence(completed.onboardingCompleted), {
    onboardingCompleted: true,
    onboardingOpen: false,
  });
});

test('manual reopen does not change the persisted completion marker', () => {
  const completed = completeOnboardingState();
  const manuallyReopened = { ...completed, onboardingOpen: true };

  assert.equal(manuallyReopened.onboardingCompleted, true);
  assert.deepEqual(onboardingStateFromPersistence(manuallyReopened.onboardingCompleted), {
    onboardingCompleted: true,
    onboardingOpen: false,
  });
});
