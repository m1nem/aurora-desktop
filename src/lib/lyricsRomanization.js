// @ts-check

const LRC_TAGS_RE = /\[(?:\d{1,2}:)?\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?\]/g;
const WORD_TAGS_RE = /<\d{1,2}:\d{2}(?:[.:]\d{1,3})?>/g;
const LANGUAGE_TAG_RE =
  /^\[(?:la|lang|language):\s*([a-z]{2,3}(?:[-_][a-z]+)?)\]\s*$/im;
const LATIN_RE = /\p{Script=Latin}/u;
const CYRILLIC_RE = /\p{Script=Cyrillic}/u;
const HIRAGANA_RE = /\p{Script=Hiragana}/u;
const KATAKANA_RE = /\p{Script=Katakana}/u;
const HAN_RE = /\p{Script=Han}/u;
const HANGUL_RE = /\p{Script=Hangul}/u;

/** @type {Record<string, string>} */
const LANGUAGE_CODES = {
  ja: 'jpn',
  jp: 'jpn',
  jpn: 'jpn',
  zh: 'cmn',
  cmn: 'cmn',
  zho: 'cmn',
  ko: 'kor',
  kor: 'kor',
  ru: 'rus',
  rus: 'rus',
  uk: 'ukr',
  ukr: 'ukr',
  be: 'bel',
  bel: 'bel',
  bg: 'bul',
  bul: 'bul',
  sr: 'srp',
  srp: 'srp',
  cnr: 'cnr',
  mk: 'mkd',
  mkd: 'mkd',
};

const CYRILLIC_LANGUAGES = ['rus', 'ukr', 'bel', 'bul', 'srp', 'cnr', 'mkd'];
const HAN_LANGUAGES = ['cmn', 'jpn'];
const romanizationCache = new Map();
let francPromise;

/**
 * @typedef {'rus' | 'ukr' | 'bel' | 'bul' | 'srp' | 'cnr' | 'mkd' | 'iso9' | 'alalc' | 'aze' | 'isv' | 'kaz' | 'mon' | 'tuk' | 'uzb'} CyrillicLanguage
 */

/** @param {string} language @returns {language is CyrillicLanguage} */
function isCyrillicLanguage(language) {
  return [
    'rus',
    'ukr',
    'bel',
    'bul',
    'srp',
    'cnr',
    'mkd',
    'iso9',
    'alalc',
    'aze',
    'isv',
    'kaz',
    'mon',
    'tuk',
    'uzb',
  ].includes(language);
}

/** @param {string} value */
function stripNonLyricTags(value) {
  return value
    .replace(LRC_TAGS_RE, ' ')
    .replace(WORD_TAGS_RE, ' ')
    .replace(/^\[(?:offset|ar|ti|al|au|by|re|ve|length|la|lang|language):.*\]\s*$/gim, ' ');
}

/** @param {string} value @param {RegExp} expression */
function countScript(value, expression) {
  let count = 0;
  for (const character of value) {
    if (expression.test(character)) count += 1;
  }
  return count;
}

/** @param {string | null | undefined} hint */
function languageFromHint(hint) {
  if (!hint) return null;
  const code = hint.trim().toLowerCase().split(/[-_]/, 1)[0];
  return LANGUAGE_CODES[code] ?? null;
}

/** @param {string} text @param {string[]} candidates */
async function detectLanguage(text, candidates) {
  if (Array.from(text).length < 10) return null;
  francPromise ??= import('franc-min');
  const { francAll } = await francPromise;
  const ranked = francAll(text, { only: candidates, minLength: 10 });
  const [best, second] = ranked;
  if (!best || best[0] === 'und' || best[1] < 0.7) return null;
  if (second && best[1] - second[1] < 0.015) return null;
  return best[0];
}

/** @param {string} text */
function cyrillicHint(text) {
  const markers = new Set();
  if (/[ґїє]/u.test(text)) markers.add('ukr');
  if (/ў/u.test(text)) markers.add('bel');
  if (/[ћђљњџ]/u.test(text)) markers.add('srp');
  if (/[ќѓѕ]/u.test(text)) markers.add('mkd');
  return markers.size === 1 ? [...markers][0] : markers.size > 1 ? 'mixed' : null;
}

/**
 * Detects romanizable scripts without mistaking isolated Han characters for
 * Japanese or Chinese, or defaulting ambiguous Cyrillic text to Russian.
 *
 * @param {string} lyrics
 * @param {string | null | undefined} languageHint
 * @returns {Promise<{
 *   counts: { latin: number, cyrillic: number, hiragana: number, katakana: number, han: number, hangul: number },
 *   romanizers: Array<{ kind: 'cyrillic' | 'korean' | 'japanese' | 'chinese', language: string }>,
 *   warnings: string[],
 *   available: boolean
 * }>}
 */
export async function detectLyricsRomanization(lyrics, languageHint) {
  const languageTag = lyrics.match(LANGUAGE_TAG_RE)?.[1];
  const hint = languageFromHint(languageHint ?? languageTag);
  const text = stripNonLyricTags(lyrics);
  const counts = {
    latin: countScript(text, LATIN_RE),
    cyrillic: countScript(text, CYRILLIC_RE),
    hiragana: countScript(text, HIRAGANA_RE),
    katakana: countScript(text, KATAKANA_RE),
    han: countScript(text, HAN_RE),
    hangul: countScript(text, HANGUL_RE),
  };
  /** @type {Array<{ kind: 'cyrillic' | 'korean' | 'japanese' | 'chinese', language: string }>} */
  const romanizers = [];
  /** @type {string[]} */
  const warnings = [];
  const kanaCount = counts.hiragana + counts.katakana;

  if (counts.cyrillic >= 3) {
    const markedLanguage = cyrillicHint(text);
    let language =
      markedLanguage ??
      (hint && CYRILLIC_LANGUAGES.includes(hint) ? hint : null);
    if (language === 'mixed') {
      warnings.push('Mixed Cyrillic languages could not be identified reliably.');
    } else if (!language) {
      language = await detectLanguage(
        [...text].filter((character) => CYRILLIC_RE.test(character)).join(''),
        CYRILLIC_LANGUAGES
      );
    }

    if (language && language !== 'mixed' && isCyrillicLanguage(language)) {
      romanizers.push({ kind: 'cyrillic', language });
    } else {
      warnings.push(
        'Cyrillic language is unclear; romanization is withheld to avoid using the wrong transliteration.'
      );
    }
  }

  if (counts.hangul >= 2) {
    romanizers.push({ kind: 'korean', language: 'kor' });
  }

  if (counts.han > 0 || kanaCount > 0) {
    if (kanaCount >= 2 || (hint === 'jpn' && counts.han >= 2)) {
      romanizers.push({ kind: 'japanese', language: 'jpn' });
    } else if (counts.han >= 3) {
      let language = hint === 'cmn' || hint === 'jpn' ? hint : null;
      if (!language) {
        language = await detectLanguage(
          [...text].filter((character) => HAN_RE.test(character)).join(''),
          HAN_LANGUAGES
        );
      }

      if (language === 'cmn') {
        romanizers.push({ kind: 'chinese', language });
      } else if (language === 'jpn') {
        romanizers.push({ kind: 'japanese', language });
      } else {
        warnings.push(
          'Han-only lyrics could be Chinese or Japanese; romanization is unavailable without a reliable language signal.'
        );
      }
    } else if (kanaCount === 1 || counts.han > 0) {
      warnings.push(
        'There is too little Japanese or Chinese script to identify the language reliably.'
      );
    }
  }

  return {
    counts,
    romanizers,
    warnings,
    available: romanizers.length > 0,
  };
}

/** @param {string} text */
async function romanizeJapanese(text) {
  const [{ tokenize }, { toRomaji }] = await Promise.all([
    import('kuromojin'),
    import('wanakana'),
  ]);
  const tokens = await tokenize(text);
  let result = '';
  let incomplete = false;
  let previousWasJapanese = false;

  for (const token of tokens) {
    const surface = token.surface_form;
    const containsJapaneseScript =
      HAN_RE.test(surface) || HIRAGANA_RE.test(surface) || KATAKANA_RE.test(surface);
    const isWhitespace = /^\s+$/u.test(surface);
    const isPunctuation = /^[\p{P}\p{S}]+$/u.test(surface);
    const reading =
      token.pronunciation && token.pronunciation !== '*'
        ? token.pronunciation
        : token.reading && token.reading !== '*'
          ? token.reading
          : null;
    const hasJapaneseReading = Boolean(reading && containsJapaneseScript);
    const romanizesKana =
      !HAN_RE.test(surface) && (HIRAGANA_RE.test(surface) || KATAKANA_RE.test(surface));
    if (reading && containsJapaneseScript) {
      if (previousWasJapanese && !isWhitespace) result += ' ';
      result += toRomaji(reading);
    } else {
      if (HAN_RE.test(surface) && !reading) incomplete = true;
      const transliterated = HIRAGANA_RE.test(surface) || KATAKANA_RE.test(surface)
        ? toRomaji(surface)
        : surface;
      if (romanizesKana && previousWasJapanese && !isWhitespace) {
        result += ' ';
      }
      result += transliterated;
    }
    previousWasJapanese =
      (hasJapaneseReading || romanizesKana) && !isPunctuation && !isWhitespace;
  }

  return { text: result.replace(/ +([,.;:!?…。、，．！？])/gu, '$1'), incomplete };
}

/**
 * @param {string} text
 * @param {Array<{ kind: string, language: string }>} romanizers
 */
async function romanizeLine(text, romanizers) {
  let result = text;
  let incompleteJapanese = false;

  for (const romanizer of romanizers) {
    if (romanizer.kind === 'cyrillic' && CYRILLIC_RE.test(result)) {
      const { default: cyrillicToLatin } = await import(
        'cyrillic-romanization'
      );
      const language = isCyrillicLanguage(romanizer.language)
        ? romanizer.language
        : 'iso9';
      result = cyrillicToLatin(result, language);
      if (language === 'ukr') {
        result = result.replace(/shh/giu, (match) =>
          match[0] === match[0].toUpperCase() ? 'Shch' : 'shch'
        );
      }
      if (CYRILLIC_RE.test(result)) {
        result = cyrillicToLatin(result, 'iso9');
      }
    } else if (
      romanizer.kind === 'japanese' &&
      (HAN_RE.test(result) || HIRAGANA_RE.test(result) || KATAKANA_RE.test(result))
    ) {
      const converted = await romanizeJapanese(result);
      result = converted.text;
      incompleteJapanese ||= converted.incomplete;
    } else if (romanizer.kind === 'chinese' && HAN_RE.test(result)) {
      const { pinyin } = await import('pinyin-pro');
      result = result.replace(
        /\p{Script=Han}+/gu,
        (characters) =>
          pinyin(characters, { toneType: 'symbol', type: 'string' })
      );
    } else if (romanizer.kind === 'korean' && HANGUL_RE.test(result)) {
      const { romanize } = await import('koroman');
      result = result.replace(/\p{Script=Hangul}+/gu, (syllables) =>
        romanize(syllables, {
          casingOption: 'lowercase',
          usePronunciationRules: true,
        })
      );
    }
  }

  return { text: result, incompleteJapanese };
}

/**
 * Romanizes parsed lyrics without changing line IDs, timestamps, or word
 * timing data. Results are cached in memory by source text and script choice.
 *
 * @param {{ text: string }[]} lines
 * @param {{ romanizers: Array<{ kind: string, language: string }> }} detection
 * @returns {Promise<{ lines: string[], incompleteJapanese: boolean }>}
 */
export async function romanizeLyrics(lines, detection) {
  const key = JSON.stringify([
    detection.romanizers,
    lines.map((line) => line.text),
  ]);
  const cached = romanizationCache.get(key);
  if (cached) return cached;

  const resultPromise = (async () => {
    let incompleteJapanese = false;
    /** @type {string[]} */
    const translated = [];
    for (const line of lines) {
      const romanized = await romanizeLine(line.text, detection.romanizers);
      incompleteJapanese ||= romanized.incompleteJapanese;
      translated.push(romanized.text);
    }
    return { lines: translated, incompleteJapanese };
  })();

  romanizationCache.set(key, resultPromise);
  if (romanizationCache.size > 48) {
    romanizationCache.delete(romanizationCache.keys().next().value);
  }

  try {
    return await resultPromise;
  } catch (error) {
    romanizationCache.delete(key);
    throw error;
  }
}

/**
 * Selects translated display text without altering source timing or word data.
 *
 * @template { { text: string } } T
 * @param {T} originalLine
 * @param {string | null | undefined} romanizedText
 * @param {boolean} showRomanized
 * @returns {T}
 */
export function selectLyricDisplayLine(
  originalLine,
  romanizedText,
  showRomanized
) {
  return showRomanized && romanizedText !== null && romanizedText !== undefined
    ? /** @type {T} */ ({ ...originalLine, text: romanizedText })
    : originalLine;
}

/**
 * Includes track identity and the exact source lyrics to prevent stale
 * romanization from being reused after a track or candidate change.
 *
 * @param {string} trackId
 * @param {string} lyrics
 * @param {Array<{ kind: string, language: string }>} romanizers
 */
export function lyricsRomanizationKey(trackId, lyrics, romanizers) {
  return JSON.stringify([trackId, lyrics, romanizers]);
}
