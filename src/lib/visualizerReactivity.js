/**
 * Audio-reactive signal shaping for the fullscreen visualizer.
 *
 * Raw band levels come from the native Rust analyzer (or the browser analyser
 * fallback). Everything here is frame-rate independent, fast-attacking on bass
 * transients and slow to release. The animation itself uses these values; it
 * never fakes energy with timers or random noise.
 */

const BAND_KEYS = ['bass', 'mid', 'treble', 'rms'];

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

function approach(previous, target, seconds, attackTau, releaseTau) {
  const tau = target > previous ? attackTau : releaseTau;
  const factor = 1 - Math.exp(-seconds / Math.max(0.0001, tau));
  return previous + (target - previous) * factor;
}

function hash01(value) {
  const raw = Math.sin(value * 12.9898) * 43758.5453;
  return raw - Math.floor(raw);
}

/**
 * @returns {{
 *   peaks: Record<string, number>,
 *   fast: Record<string, number>,
 *   slow: Record<string, number>,
 *   energy: number,
 *   bass: number,
 *   mid: number,
 *   treble: number,
 *   pulse: number,
 *   beatFlash: number,
 *   beatStrength: number,
 *   beatCount: number,
 *   wobble: number,
 *   wobbleTarget: number,
 *   phase: number,
 *   time: number,
 *   lastBeatAt: number,
 * }}
 */
export function createReactivityState() {
  return {
    peaks: { bass: 0.05, mid: 0.05, treble: 0.05, rms: 0.05 },
    fast: { bass: 0, mid: 0, treble: 0, rms: 0 },
    slow: { bass: 0, mid: 0, treble: 0, rms: 0 },
    energy: 0,
    bass: 0,
    mid: 0,
    treble: 0,
    pulse: 0,
    beatFlash: 0,
    beatStrength: 0,
    beatCount: 0,
    wobble: 0,
    wobbleTarget: 0,
    phase: 0,
    time: 0,
    lastBeatAt: -1,
  };
}

/**
 * Mutates and returns the reactivity state for one animation frame.
 *
 * @param {ReturnType<typeof createReactivityState>} state
 * @param {{ bass?: number, mid?: number, treble?: number, rms?: number }} raw
 * @param {number} dtMs
 */
export function updateVisualizerReactivity(state, raw, dtMs) {
  const seconds = clamp(Number.isFinite(dtMs) ? dtMs : 16, 1, 120) / 1000;
  state.time += seconds;

  for (const key of BAND_KEYS) {
    const value = clamp(Number(raw?.[key]) || 0, 0, 1.5);
    // Slow adaptive gain keeps tracks with different mastering levels visually
    // comparable without flattening the loud/quiet contrast inside one track.
    const peakDecay = Math.exp(-seconds / 4.5);
    state.peaks[key] = Math.max(
      0.04,
      state.peaks[key] * peakDecay,
      value * 1.12
    );
    const normalized = clamp(value / state.peaks[key], 0, 1.15);

    // Fast attack (~22 ms) for drum hits, smooth release (~170 ms). The slower
    // envelope supplies the baseline that transient detection compares against.
    state.fast[key] = approach(
      state.fast[key],
      normalized,
      seconds,
      0.022,
      0.17
    );
    state.slow[key] = approach(
      state.slow[key],
      normalized,
      seconds,
      0.7,
      0.85
    );
  }

  const bassTransient =
    Math.max(0, state.fast.bass - state.slow.bass * 0.82) +
    Math.max(0, state.fast.rms - state.slow.rms * 0.88) * 0.25;
  state.pulse = Math.max(
    bassTransient,
    state.pulse * Math.exp(-seconds / 0.19)
  );

  if (state.pulse > 0.16 && state.time - state.lastBeatAt > 0.14) {
    state.lastBeatAt = state.time;
    state.beatCount += 1;
    state.beatStrength = clamp(0.35 + state.pulse * 1.6, 0, 1);
    state.beatFlash = 1;
    // Each beat gets a slightly different wobble target, driven by the beat
    // itself (not a free-running random timer).
    state.wobbleTarget = hash01(state.beatCount * 1.37) * 2 - 1;
  }
  state.beatFlash = Math.max(
    0,
    state.beatFlash - seconds * 3.2
  );
  state.wobble +=
    (state.wobbleTarget - state.wobble) *
    (1 - Math.exp(-seconds / 0.16));

  state.bass = clamp(state.fast.bass + state.pulse * 0.35, 0, 1.2);
  state.mid = clamp(state.fast.mid, 0, 1);
  state.treble = clamp(state.fast.treble, 0, 1);
  state.energy = clamp(
    state.bass * 0.58 +
      state.mid * 0.25 +
      state.treble * 0.12 +
      state.fast.rms * 0.05,
    0,
    1.2
  );

  // Quiet passages still move, just slowly. Energetic passages speed up.
  const phaseSpeed =
    0.1 + state.energy * 1.5 + state.pulse * 0.9;
  state.phase += seconds * phaseSpeed;
  return state;
}
