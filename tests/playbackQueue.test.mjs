import assert from 'node:assert/strict';
import test from 'node:test';
import {
  buildLibraryQueue,
  buildPlaylistQueue,
  stepPlaybackQueue,
} from '../src/lib/playbackQueue.js';
import {
  appendPlaylistEntry,
  movePlaylistEntry,
  removePlaylistEntry,
} from '../src/lib/playlistEntries.js';

const track = (id, source = 'youtube') => ({
  id,
  title: `Track ${id}`,
  author: 'Artist',
  duration: 100,
  thumbnail: '',
  url: `/api/media/downloads/${id}.mp3`,
  filePath: `/media/${id}.mp3`,
  source,
});

test('playlist playback follows playlist order, not library import order', () => {
  // Library order is C, A, B (e.g. import/download order).
  const tracks = [track('c'), track('a'), track('b')];
  let playlist = { id: 'pl', name: 'Ordered', trackIds: [], entryIds: [] };
  playlist = appendPlaylistEntry(playlist, 'b', 'entry-b');
  playlist = appendPlaylistEntry(playlist, 'c', 'entry-c');
  playlist = appendPlaylistEntry(playlist, 'a', 'entry-a');

  const queue = buildPlaylistQueue(playlist, tracks);
  assert.deepEqual(
    queue.map((entry) => entry.trackId),
    ['b', 'c', 'a']
  );

  const first = stepPlaybackQueue(queue, 'entry-b', 'b', 1, tracks);
  assert.equal(first?.track.id, 'c');
  const second = stepPlaybackQueue(queue, first?.entry.entryId ?? null, 'c', 1, tracks);
  assert.equal(second?.track.id, 'a');
  const wrapped = stepPlaybackQueue(queue, second?.entry.entryId ?? null, 'a', 1, tracks);
  assert.equal(wrapped?.track.id, 'b');
  const previous = stepPlaybackQueue(queue, 'entry-b', 'b', -1, tracks);
  assert.equal(previous?.track.id, 'a');
});

test('duplicate playlist entries keep distinct identities while playing the same track', () => {
  const tracks = [track('a')];
  let playlist = { id: 'pl', name: 'Dupes', trackIds: [], entryIds: [] };
  playlist = appendPlaylistEntry(playlist, 'a', 'entry-1');
  playlist = appendPlaylistEntry(playlist, 'a', 'entry-2');

  const queue = buildPlaylistQueue(playlist, tracks);
  assert.deepEqual(
    queue.map((entry) => entry.entryId),
    ['entry-1', 'entry-2']
  );
  const next = stepPlaybackQueue(queue, 'entry-1', 'a', 1, tracks);
  assert.equal(next?.entry.entryId, 'entry-2');
  assert.equal(next?.track.id, 'a');
});

test('removing or reordering playlist entries changes the active queue order', () => {
  const tracks = [track('a'), track('b'), track('c')];
  let playlist = { id: 'pl', name: 'Editable', trackIds: [], entryIds: [] };
  playlist = appendPlaylistEntry(playlist, 'a', 'entry-a');
  playlist = appendPlaylistEntry(playlist, 'b', 'entry-b');
  playlist = appendPlaylistEntry(playlist, 'c', 'entry-c');

  const reordered = movePlaylistEntry(playlist, 2, 0);
  assert.deepEqual(
    buildPlaylistQueue(reordered, tracks).map((entry) => entry.trackId),
    ['c', 'a', 'b']
  );

  const removed = removePlaylistEntry(reordered, 'entry-a');
  assert.deepEqual(
    buildPlaylistQueue(removed, tracks).map((entry) => entry.trackId),
    ['c', 'b']
  );
});

test('switching playlists replaces the queue and skips unplayable entries', () => {
  const tracks = [
    track('a'),
    track('b'),
    track('imported', 'imported'),
    track('missing-audio', 'local'),
  ];
  tracks[3].url = '';
  tracks[3].filePath = '';

  let first = { id: 'pl-1', name: 'First', trackIds: [], entryIds: [] };
  first = appendPlaylistEntry(first, 'a', 'a-1');
  first = appendPlaylistEntry(first, 'imported', 'i-1');
  let second = { id: 'pl-2', name: 'Second', trackIds: [], entryIds: [] };
  second = appendPlaylistEntry(second, 'b', 'b-1');
  second = appendPlaylistEntry(second, 'missing-audio', 'm-1');
  second = appendPlaylistEntry(second, 'a', 'a-2');

  assert.deepEqual(
    buildPlaylistQueue(first, tracks).map((entry) => entry.trackId),
    ['a']
  );
  const secondQueue = buildPlaylistQueue(second, tracks);
  assert.deepEqual(
    secondQueue.map((entry) => entry.trackId),
    ['b', 'a']
  );

  // A running queue from playlist 1 must not leak into playlist 2 playback.
  const switched = stepPlaybackQueue(secondQueue, 'a-1', 'a', 1, tracks);
  assert.equal(switched?.track.id, 'b');
});

test('queues reload consistently after a serialization round trip', () => {
  const tracks = [track('a'), track('b')];
  let playlist = { id: 'pl', name: 'Persisted', trackIds: [], entryIds: [] };
  playlist = appendPlaylistEntry(playlist, 'b', 'entry-b');
  playlist = appendPlaylistEntry(playlist, 'a', 'entry-a');
  playlist = appendPlaylistEntry(playlist, 'b', 'entry-b-2');

  const restoredPlaylist = JSON.parse(JSON.stringify(playlist));
  const restoredTracks = JSON.parse(JSON.stringify(tracks));
  const queue = buildPlaylistQueue(restoredPlaylist, restoredTracks);
  assert.deepEqual(
    queue.map((entry) => [entry.entryId, entry.trackId]),
    [
      ['entry-b', 'b'],
      ['entry-a', 'a'],
      ['entry-b-2', 'b'],
    ]
  );
});

test('library fallback queue follows library order', () => {
  const tracks = [track('c'), track('a'), track('b')];
  assert.deepEqual(
    buildLibraryQueue(tracks).map((entry) => entry.trackId),
    ['c', 'a', 'b']
  );
});
