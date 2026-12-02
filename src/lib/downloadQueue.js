/**
 * @template {{ id: string }} T
 * @param {T[]} selected
 * @param {T} item
 * @returns {T[]}
 */
export function addQueueItem(selected, item) {
  return selected.some((entry) => entry.id === item.id)
    ? selected
    : [...selected, item];
}

/**
 * @template {{ id: string }} T
 * @param {T[]} selected
 * @param {string} id
 * @returns {T[]}
 */
export function removeQueueItem(selected, id) {
  return selected.filter((entry) => entry.id !== id);
}

/**
 * @template {{ id: string }} T
 * @param {T[]} selected
 * @returns {boolean}
 */
export function isQueueSelectionMode(selected) {
  return selected.length > 0;
}

/**
 * Downloads in the exact input order. Failures are reported per item and do
 * not prevent later items from running. Cancellation stops before the next
 * item and leaves unstarted entries available to resume.
 *
 * @template {{ id: string }} T
 * @template R
 * @param {T[]} items
 * @param {{
 *   download: (item: T) => Promise<R>,
 *   shouldCancel?: () => boolean,
 *   onStart?: (item: T, index: number) => void,
 *   onComplete?: (item: T, result: R, index: number) => void,
 *   onFailure?: (item: T, error: unknown, index: number) => void,
 * }} handlers
 */
export async function runQueueInOrder(items, handlers) {
  const outcomes = [];

  for (let index = 0; index < items.length; index += 1) {
    if (handlers.shouldCancel?.()) {
      return {
        cancelled: true,
        outcomes,
        pending: items.slice(index),
      };
    }

    const item = items[index];
    handlers.onStart?.(item, index);
    try {
      const result = await handlers.download(item);
      handlers.onComplete?.(item, result, index);
      outcomes.push({ item, status: 'completed', result });
    } catch (error) {
      handlers.onFailure?.(item, error, index);
      outcomes.push({ item, status: 'failed', error });
    }
  }

  return { cancelled: false, outcomes, pending: [] };
}
