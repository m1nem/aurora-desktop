import assert from 'node:assert/strict';
import test from 'node:test';
import { estimateWordTimings, wordsForLyricDisplay } from '../src/lib/lyricsSync.js';

const lineStart = 12.25;
const lineEnd = 16.75;

test('estimates displayed word timings for Japanese Hepburn derived from Kanji', () => {
  const words = estimateWordTimings('kyoo wa tenki desu', lineStart, lineEnd);

  assert.deepEqual(
    words.map(({ text }) => text),
    ['kyoo', 'wa', 'tenki', 'desu']
  );
  assert.equal(words[0].start, lineStart);
  assert.ok(words.at(-1).end > words[0].start);
  assert.ok(words.at(-1).end <= lineEnd);
  assert.ok(words.every((word, index) => {
    const previous = words[index - 1];
    return (
      word.start >= lineStart &&
      word.end <= lineEnd &&
      word.end > word.start &&
      (!previous || word.start === previous.end)
    );
  }));
});

test('estimates romanized Cyrillic, Korean, and Chinese words from displayed text', () => {
  const examples = [
    'Privet, kak dela?',
    'annyeonghaseyo, saranghaeyo',
    'nǐ hǎo shì jiè',
  ];

  for (const text of examples) {
    const words = estimateWordTimings(text, lineStart, lineEnd);
    assert.ok(words.length > 1, `${text} should have multiple timed words`);
    assert.equal(words[0].start, lineStart);
    assert.ok(words.at(-1).end <= lineEnd);
    assert.ok(words.every((word) => word.text.length > 0));
  }
});

test('uses the selected display representation and preserves source timestamps', () => {
  const originalWords = [
    { text: '今日は', trailingSpace: '', start: lineStart, end: 14.5 },
  ];
  const line = {
    time: lineStart,
    endTime: lineEnd,
    text: '今日は天気です',
    words: originalWords,
  };
  const romanizedWords = wordsForLyricDisplay(
    line,
    'kyoo wa tenki desu',
    true
  );
  const restoredWords = wordsForLyricDisplay(line, line.text, false);

  assert.deepEqual(romanizedWords.map(({ text }) => text), [
    'kyoo',
    'wa',
    'tenki',
    'desu',
  ]);
  assert.equal(romanizedWords[0].start, line.time);
  assert.ok(romanizedWords.at(-1).end > romanizedWords[0].start);
  assert.ok(romanizedWords.at(-1).end <= line.endTime);
  assert.equal(restoredWords, originalWords);
  assert.equal(line.time, lineStart);
  assert.equal(line.endTime, lineEnd);
});

test('handles different line lengths and punctuation without exceeding line intervals', () => {
  const shortLine = estimateWordTimings('a!', lineStart, lineEnd);
  const longLine = estimateWordTimings(
    'a considerably longer romanized phrase, with punctuation!',
    lineStart,
    lineEnd
  );

  assert.equal(shortLine[0].text, 'a!');
  assert.ok(longLine.length > shortLine.length);
  assert.ok(
    [...shortLine, ...longLine].every(
      (word) => word.start >= lineStart && word.end <= lineEnd
    )
  );
});
