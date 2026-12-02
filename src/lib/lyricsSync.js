const VOWEL_GROUP_RE = /[aeiouyąęóAEIOUYĄĘÓàáâãäåèéêëìíîïòôõöùúûü]+/g;

/**
 * Estimate word and character timing for the text that is actually displayed.
 *
 * @param {string} text
 * @param {number} lineStart
 * @param {number} rawLineEnd
 * @returns {Array<{ text: string, trailingSpace: string, start: number, end: number }>}
 */
export function estimateWordTimings(text, lineStart, rawLineEnd) {
  const trimmed = text.trim();
  if (!trimmed) return [];

  const tokens = trimmed.match(/\S+\s*/g) || [trimmed];
  const nonSpaceChars = trimmed.replace(/\s+/g, '').length;
  const wordCount = tokens.length;

  const rawGap = Math.max(0.3, rawLineEnd - lineStart);
  const naturalSpan = Math.max(1.0, nonSpaceChars * 0.125 + wordCount * 0.14);
  const effectiveDuration =
    rawGap > naturalSpan * 1.8 && rawGap > 4.2
      ? Math.min(rawGap * 0.85, naturalSpan * 1.4)
      : rawGap * 0.96;

  const weights = tokens.map((tok) => {
    const clean = tok.trim();
    const core = clean.replace(/[^\p{L}\p{N}]/gu, '');
    const coreLen = Math.max(1, core.length);
    const vowelGroups = (clean.match(VOWEL_GROUP_RE) || []).length;
    const punctPause = /[.!?…]$/.test(clean)
      ? 0.85
      : /[,;:\-—]$/.test(clean)
        ? 0.45
        : 0;
    return Math.max(0.55, coreLen * 0.7 + vowelGroups * 0.6 + punctPause);
  });

  const totalWeight = weights.reduce((acc, weight) => acc + weight, 0) || 1;
  let cursor = lineStart;

  return tokens.map((token, index) => {
    const match = token.match(/^(\S+)(\s*)$/);
    const wordText = match ? match[1] : token.trim();
    const trailingSpace = match ? match[2] : ' ';
    const slice = (weights[index] / totalWeight) * effectiveDuration;
    const start = cursor;
    const end =
      index === tokens.length - 1 ? lineStart + effectiveDuration : cursor + slice;
    cursor = end;

    return {
      text: wordText,
      trailingSpace,
      start,
      end: Math.max(start + 0.05, end),
    };
  });
}

/**
 * Keep source timings unchanged in Original mode; Romanized text needs fresh
 * estimates because its word and character offsets differ from the source.
 *
 * @param {{ time: number, endTime: number, words: Array<{ text: string, trailingSpace: string, start: number, end: number }> }} line
 * @param {string} displayText
 * @param {boolean} isRomanized
 */
export function wordsForLyricDisplay(line, displayText, isRomanized) {
  return isRomanized
    ? estimateWordTimings(displayText, line.time, line.endTime)
    : line.words;
}
