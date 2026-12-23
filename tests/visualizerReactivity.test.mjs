import assert from 'node:assert/strict';
import test from 'node:test';
import {
  createReactivityState,
  updateVisualizerReactivity,
} from '../src/lib/visualizerReactivity.js';

const silence = { bass: 0, mid: 0, treble: 0, rms: 0 };
const loudBass = { bass: 0.8, mid: 0.05, treble: 0.02, rms: 0.55 };

function feed(state, levels, frames, dt = 16) {
  for (let frame = 0; frame < frames; frame += 1) {
    updateVisualizerReactivity(state, levels, dt);
  }
  return state;
}

test('bass transients produce varying pulses and beat events', () => {
  const state = feed(createReactivityState(), loudBass, 90);
  assert.ok(state.energy > 0.2, `energy should rise: ${state.energy}`);
  assert.ok(state.beatCount > 0, 'bass hits should register beats');
  assert.ok(state.pulse > 0, 'bass transient should produce a pulse');

  const strong = feed(createReactivityState(), loudBass, 60);
  feed(strong, silence, 30);
  const strongSnapshot = JSON.parse(JSON.stringify(strong));
  const weakSnapshot = JSON.parse(JSON.stringify(strong));
  updateVisualizerReactivity(strongSnapshot, loudBass, 16);
  updateVisualizerReactivity(weakSnapshot, { ...loudBass, bass: 0.2, rms: 0.15 }, 16);
  assert.ok(
    strongSnapshot.pulse > weakSnapshot.pulse,
    'stronger bass hits should produce stronger pulses'
  );
});

test('quiet passages slow down but never freeze', () => {
  const energetic = feed(createReactivityState(), loudBass, 180);
  const quiet = feed(createReactivityState(), loudBass, 180);
  feed(quiet, silence, 120);

  const energeticPhase = energetic.phase;
  const quietPhase = quiet.phase;
  feed(energetic, loudBass, 60);
  feed(quiet, silence, 60);
  const energeticDelta = energetic.phase - energeticPhase;
  const quietDelta = quiet.phase - quietPhase;

  assert.ok(energeticDelta > quietDelta, 'quiet visuals must move more slowly');
  assert.ok(quietDelta > 0, 'quiet visuals must not freeze');

  const idle = feed(createReactivityState(), silence, 300);
  const idlePhase = idle.phase;
  feed(idle, silence, 60);
  assert.ok(idle.phase > idlePhase, 'the idle animation keeps advancing');
});

test('adaptive gain makes soft and loud masters produce comparable reactivity', () => {
  const loud = feed(createReactivityState(), loudBass, 180);
  const soft = feed(
    createReactivityState(),
    { bass: 0.16, mid: 0.01, treble: 0.004, rms: 0.11 },
    180
  );
  assert.ok(loud.fast.bass > 0.6);
  assert.ok(soft.fast.bass > 0.6);
  assert.ok(
    Math.abs(loud.fast.bass - soft.fast.bass) < 0.25,
    `soft=${soft.fast.bass} loud=${loud.fast.bass}`
  );
});

test('analysis is deterministic for identical input frames', () => {
  const left = feed(createReactivityState(), loudBass, 120);
  const right = feed(createReactivityState(), loudBass, 120);
  assert.equal(left.phase, right.phase);
  assert.equal(left.pulse, right.pulse);
  assert.equal(left.beatCount, right.beatCount);
  assert.equal(left.wobble, right.wobble);
});
