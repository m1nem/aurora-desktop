import assert from 'node:assert/strict';
import test from 'node:test';
import {
  appendPlaylistEntry,
  buildPlayOrder,
  getPlaylistEntries,
  mergePlaylistEntries,
  movePlaylistEntry,
  normalizePlaylistEntries,
  reconcilePlayOrder,
  removePlaylistEntry,
  stablePlaylistEntryId,
} from '../src/lib/playlistEntries.js';

const playlist = (trackIds, entryIds) => ({
  id: 'pl-1',
  name: 'Test',
  trackIds,
  entryIds,
  createdAt: 1,
});

test('legacy playlists receive stable unique entry ids without collapsing duplicates', () => {
  const legacy = { id: 'pl-1', name: 'Legacy', trackIds: ['a', 'a', 'b'] };
  const first = normalizePlaylistEntries(legacy);
  const second = normalizePlaylistEntries(legacy);

  assert.deepEqual(first.trackIds, ['a', 'a', 'b']);
  assert.equal(first.entryIds.length, 3);
  assert.equal(new Set(first.entryIds).size, 3);
  assert.deepEqual(first.entryIds, second.entryIds, 'migration must be deterministic');
  assert.deepEqual(
    normalizePlaylistEntries(first).entryIds,
    first.entryIds,
    'normalization must not churn existing ids'
  );
  assert.notEqual(
    stablePlaylistEntryId('pl-1', 0, 'a'),
    stablePlaylistEntryId('pl-1', 1, 'a')
  );
});

test('duplicate tracks keep separate entry identities through add/remove/reorder', () => {
  let list = playlist([], []);
  list = appendPlaylistEntry(list, 'a', 'entry-a1');
  list = appendPlaylistEntry(list, 'a', 'entry-a2');
  list = appendPlaylistEntry(list, 'b', 'entry-b1');

  assert.deepEqual(list.trackIds, ['a', 'a', 'b']);
  assert.deepEqual(list.entryIds, ['entry-a1', 'entry-a2', 'entry-b1']);

  const removed = removePlaylistEntry(list, 'entry-a1');
  assert.deepEqual(removed.trackIds, ['a', 'b']);
  assert.deepEqual(removed.entryIds, ['entry-a2', 'entry-b1']);

  const moved = movePlaylistEntry(list, 2, 0);
  assert.deepEqual(moved.trackIds, ['b', 'a', 'a']);
  assert.deepEqual(moved.entryIds, ['entry-b1', 'entry-a1', 'entry-a2']);
  assert.deepEqual(getPlaylistEntries(moved).map((entry) => entry.entryId), [
    'entry-b1',
    'entry-a1',
    'entry-a2',
  ]);
});

test('merging playlists unions by entry id and preserves duplicates', () => {
  const current = playlist(['a'], ['entry-1']);
  const incoming = playlist(['a', 'a'], ['entry-1', 'entry-2']);
  const merged = mergePlaylistEntries(current, incoming);
  assert.deepEqual(merged.trackIds, ['a', 'a']);
  assert.deepEqual(merged.entryIds, ['entry-1', 'entry-2']);
});

test('shuffle order keeps the current entry first and disabling it restores playlist order', () => {
  const queue = [
    { entryId: 'one', trackId: 'a' },
    { entryId: 'two', trackId: 'b' },
    { entryId: 'three', trackId: 'c' },
  ];
  const shuffled = buildPlayOrder(queue, 'two', true, () => 0.25);
  assert.equal(shuffled[0].entryId, 'two');
  assert.deepEqual(
    shuffled.map((entry) => entry.entryId).sort(),
    queue.map((entry) => entry.entryId).sort()
  );
  assert.deepEqual(queue.map((entry) => entry.entryId), ['one', 'two', 'three']);

  const restored = buildPlayOrder(queue, 'two', false);
  assert.deepEqual(restored.map((entry) => entry.entryId), ['one', 'two', 'three']);
});

test('reconcilePlayOrder filters removed entries and appends new ones without reshuffling', () => {
  const order = [
    { entryId: 'two', trackId: 'b' },
    { entryId: 'one', trackId: 'a' },
  ];
  const queue = [
    { entryId: 'one', trackId: 'a' },
    { entryId: 'two', trackId: 'b' },
    { entryId: 'three', trackId: 'c' },
  ];
  assert.deepEqual(
    reconcilePlayOrder(order, queue).map((entry) => entry.entryId),
    ['two', 'one', 'three']
  );
});
