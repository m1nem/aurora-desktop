/**
 * @param {unknown} value
 */
export function onboardingStateFromPersistence(value) {
  const onboardingCompleted = value === true;
  return {
    onboardingCompleted,
    onboardingOpen: !onboardingCompleted,
  };
}

export function completeOnboardingState() {
  return {
    onboardingCompleted: true,
    onboardingOpen: false,
  };
}
