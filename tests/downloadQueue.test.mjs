import assert from 'node:assert/strict';
import test from 'node:test';
import {
  addQueueItem,
  isQueueSelectionMode,
  removeQueueItem,
  runQueueInOrder,
} from '../src/lib/downloadQueue.js';

const item = (id, title = id) => ({ id, title });

test('selection mode starts with the first selected item and spans searches', () => {
  let selected = [];
  assert.equal(isQueueSelectionMode(selected), false);

  selected = addQueueItem(selected, item('a'));
  const firstSearchResults = [item('a')];
  const secondSearchResults = [item('b')];
  selected = addQueueItem(selected, secondSearchResults[0]);

  assert.equal(isQueueSelectionMode(selected), true);
  assert.deepEqual(selected.map((entry) => entry.id), ['a', 'b']);
  assert.deepEqual(firstSearchResults.map((entry) => entry.id), ['a']);
});

test('selection rejects duplicate video IDs and re-adding appends at the end', () => {
  let selected = [item('a', 'Same title'), item('b', 'Same title')];
  const unchanged = addQueueItem(selected, item('a', 'Different metadata'));
  assert.equal(unchanged, selected);

  selected = removeQueueItem(selected, 'a');
  selected = addQueueItem(selected, item('a', 'Same title'));
  assert.deepEqual(selected.map((entry) => entry.id), ['b', 'a']);
});

test('queue downloads sequentially in selection order and continues after failure', async () => {
  const selected = [item('a'), item('b'), item('c')];
  const downloadOrder = [];
  const inserted = [];
  let activeDownloads = 0;
  let maxActiveDownloads = 0;

  const result = await runQueueInOrder(selected, {
    download: async (entry) => {
      activeDownloads += 1;
      maxActiveDownloads = Math.max(maxActiveDownloads, activeDownloads);
      downloadOrder.push(entry.id);
      await new Promise((resolve) => setTimeout(resolve, 1));
      activeDownloads -= 1;
      if (entry.id === 'b') throw new Error('unavailable');
      return { id: entry.id };
    },
    onComplete: (_entry, track) => inserted.push(track.id),
  });

  assert.deepEqual(downloadOrder, ['a', 'b', 'c']);
  assert.deepEqual(inserted, ['a', 'c']);
  assert.equal(maxActiveDownloads, 1);
  assert.deepEqual(
    result.outcomes.map((outcome) => outcome.status),
    ['completed', 'failed', 'completed']
  );
  assert.equal(result.cancelled, false);
});

test('cancellation leaves unstarted items pending', async () => {
  const started = [];
  let cancel = false;
  const result = await runQueueInOrder(
    [item('a'), item('b'), item('c')],
    {
      download: async (entry) => {
        started.push(entry.id);
        cancel = true;
      },
      shouldCancel: () => cancel,
    }
  );

  assert.deepEqual(started, ['a']);
  assert.equal(result.cancelled, true);
  assert.deepEqual(result.pending.map((entry) => entry.id), ['b', 'c']);
});
