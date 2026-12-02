import assert from 'node:assert/strict';
import test from 'node:test';
import {
  detectLyricsRomanization,
  lyricsRomanizationKey,
  romanizeLyrics,
  selectLyricDisplayLine,
} from '../src/lib/lyricsRomanization.js';
import { lyricsDisplayModeFromPersistence } from '../src/lib/lyricsDisplayPreference.js';

function romanizerKind(detection) {
  return detection.romanizers.map(({ kind }) => kind);
}

test('detects Russian and language-specific Ukrainian Cyrillic', async () => {
  const russian = await detectLyricsRomanization(
    '[00:01.20]Привет, как дела? Это русский текст для проверки языка.'
  );
  const ukrainian = await detectLyricsRomanization(
    'Ще не вмерла України і слава, і воля, ще нам, браття молодії, усміхнеться доля.'
  );
  const taggedRussian = await detectLyricsRomanization(
    '[la:ru]\nЯ помню чудное мгновенье: передо мной явилась ты.'
  );

  assert.deepEqual(romanizerKind(russian), ['cyrillic']);
  assert.equal(russian.romanizers[0].language, 'rus');
  assert.equal(russian.counts.latin, 0);
  assert.deepEqual(romanizerKind(ukrainian), ['cyrillic']);
  assert.equal(ukrainian.romanizers[0].language, 'ukr');
  assert.equal(taggedRussian.romanizers[0].language, 'rus');
  assert.equal(taggedRussian.counts.latin, 0);
  const ukrainianResult = await romanizeLyrics(
    [{ text: 'Ще не вмерла України' }],
    ukrainian
  );
  assert.match(ukrainianResult.lines[0], /^Shche ne vmerla Ukrainy/);
  assert.doesNotMatch(ukrainianResult.lines[0], /\p{Script=Cyrillic}/u);
});

test('detects Hiragana, Katakana, and mixed Japanese Kanji and Kana', async () => {
  assert.deepEqual(
    romanizerKind(await detectLyricsRomanization('あの日の夢を忘れない')),
    ['japanese']
  );
  assert.deepEqual(
    romanizerKind(await detectLyricsRomanization('サヨナラを言わないで')),
    ['japanese']
  );
  assert.deepEqual(
    romanizerKind(await detectLyricsRomanization('今日は天気です')),
    ['japanese']
  );
});

test('detects Han-only Chinese context and Korean Hangul', async () => {
  assert.deepEqual(
    romanizerKind(
      await detectLyricsRomanization('你好世界，今天一起听音乐，明天再见')
    ),
    ['chinese']
  );
  assert.deepEqual(
    romanizerKind(await detectLyricsRomanization('안녕하세요, 사랑해요')),
    ['korean']
  );
});

test('does not guess between Chinese and Japanese or on short text', async () => {
  const ambiguousHan = await detectLyricsRomanization('愛');
  const shortCyrillic = await detectLyricsRomanization('Привет');

  assert.equal(ambiguousHan.available, false);
  assert.match(ambiguousHan.warnings[0], /Chinese or Japanese|too little/);
  assert.equal(shortCyrillic.available, false);
  assert.match(shortCyrillic.warnings[0], /Cyrillic language is unclear/);
});

test('romanizes mixed Latin and Cyrillic while preserving Latin text', async () => {
  const source = 'Hello! Привет, как дела? Это русский текст для проверки языка.';
  const detection = await detectLyricsRomanization(source);
  const result = await romanizeLyrics([{ text: source }], detection);

  assert.match(result.lines[0], /^Hello! Privet,/);
  assert.doesNotMatch(result.lines[0], /\p{Script=Cyrillic}/u);
});

test('uses Hepburn readings for Japanese Kana and Kanji', async () => {
  const detection = await detectLyricsRomanization('今日は天気です');
  const result = await romanizeLyrics([{ text: '今日は天気です' }], detection);
  const katakanaText = 'トウキョウでラーメン';
  const katakanaDetection = await detectLyricsRomanization(katakanaText);
  const katakanaResult = await romanizeLyrics(
    [{ text: katakanaText }],
    katakanaDetection
  );

  assert.equal(result.lines[0], 'kyoo wa tenki desu');
  assert.equal(katakanaResult.lines[0], 'toukyou de raamen');
  const mixedJapanese = 'LOVE 未来は楽しい';
  const mixedJapaneseDetection =
    await detectLyricsRomanization(mixedJapanese);
  const mixedJapaneseResult = await romanizeLyrics(
    [{ text: mixedJapanese }],
    mixedJapaneseDetection
  );
  assert.match(mixedJapaneseResult.lines[0], /^LOVE /);
  assert.equal(
    (await romanizeLyrics([{ text: '今日は天気です' }], detection)).lines[0],
    result.lines[0]
  );
});

test('uses tone-marked Hanyu Pinyin and Revised Romanization', async () => {
  const chinese = await detectLyricsRomanization(
    '你好世界，今天一起听音乐，明天再见'
  );
  const korean = await detectLyricsRomanization('안녕하세요, 사랑해요');
  const pinyin = await romanizeLyrics(
    [{ text: 'Hello! 你好世界，今天一起听音乐，明天再见' }],
    chinese
  );
  const hangul = await romanizeLyrics(
    [{ text: '안녕하세요, 사랑해요' }],
    korean
  );
  const mixedHangul = await romanizeLyrics(
    [{ text: 'LOVE 안녕하세요' }],
    korean
  );

  assert.match(pinyin.lines[0], /^Hello! nǐ hǎo shì jiè/);
  assert.match(hangul.lines[0], /annyeonghaseyo, saranghaeyo/);
  assert.equal(mixedHangul.lines[0], 'LOVE annyeonghaseyo');
});

test('preserves unknown Kanji when the local dictionary has no reading', async () => {
  const detection = await detectLyricsRomanization('𠮷𠮷', 'ja');
  const result = await romanizeLyrics([{ text: '𠮷𠮷' }], detection);

  assert.deepEqual(romanizerKind(detection), ['japanese']);
  assert.equal(result.lines[0], '𠮷𠮷');
  assert.equal(result.incompleteJapanese, true);
});

test('switches display text without mutating synchronized source lines', async () => {
  const line = {
    id: 'lrc-1',
    time: 12.25,
    endTime: 15,
    text: '今日は天気です',
    words: [{ text: '今日は', start: 12.25, end: 13.2 }],
  };
  const original = structuredClone(line);
  const detection = await detectLyricsRomanization(line.text);
  const result = await romanizeLyrics([line], detection);
  const romanized = selectLyricDisplayLine(line, result.lines[0], true);
  const restored = selectLyricDisplayLine(line, result.lines[0], false);

  assert.equal(romanized.text, 'kyoo wa tenki desu');
  assert.equal(romanized.time, original.time);
  assert.equal(romanized.endTime, original.endTime);
  assert.deepEqual(romanized.words, original.words);
  assert.equal(restored, line);
  assert.deepEqual(line, original);
});

test('unsupported romanization falls back to original without changing preference', () => {
  const line = { id: 'plain-1', time: 3, endTime: 6, text: 'Original text' };
  const preference = lyricsDisplayModeFromPersistence('romanized');

  assert.equal(selectLyricDisplayLine(line, null, preference === 'romanized'), line);
  assert.equal(preference, 'romanized');
});

test('track and source changes produce distinct romanization cache keys', () => {
  const romanizers = [{ kind: 'japanese', language: 'jpn' }];
  const first = lyricsRomanizationKey('track-a', '今日は天気です', romanizers);

  assert.notEqual(
    first,
    lyricsRomanizationKey('track-b', '今日は天気です', romanizers)
  );
  assert.notEqual(
    first,
    lyricsRomanizationKey('track-a', '今日は雨です', romanizers)
  );
});
