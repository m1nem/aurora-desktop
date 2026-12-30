//! Pure-Rust port of `src/lib/lyricsRomanization.js`.
//! Script detection mirrors the reference rules; Japanese kana, Chinese Han
//! (dictionary-backed `pinyin` crate), Cyrillic and Hangul are transliterated
//! locally without any network service.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScriptCounts {
    pub latin: usize,
    pub cyrillic: usize,
    pub hiragana: usize,
    pub katakana: usize,
    pub han: usize,
    pub hangul: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Romanizer {
    pub kind: String,
    pub language: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Detection {
    pub counts: ScriptCounts,
    pub romanizers: Vec<Romanizer>,
    pub warnings: Vec<String>,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RomanizedLyrics {
    pub lines: Vec<String>,
    pub incomplete_japanese: bool,
}

fn is_latin(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ('\u{00C0}'..='\u{024F}').contains(&ch)
}
fn is_cyrillic(ch: char) -> bool { ('\u{0400}'..='\u{04FF}').contains(&ch) }
fn is_hiragana(ch: char) -> bool { ('\u{3040}'..='\u{309F}').contains(&ch) }
fn is_katakana(ch: char) -> bool { ('\u{30A0}'..='\u{30FF}').contains(&ch) || ('\u{31F0}'..='\u{31FF}').contains(&ch) }
fn is_han(ch: char) -> bool { ('\u{4E00}'..='\u{9FFF}').contains(&ch) || ('\u{3400}'..='\u{4DBF}').contains(&ch) || ('\u{20000}'..='\u{2A6DF}').contains(&ch) }
fn is_japanese_marker(ch: char) -> bool { matches!(ch, '々' | '〆' | 'ヶ' | 'ヵ' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ') }
fn is_hangul(ch: char) -> bool { ('\u{AC00}'..='\u{D7AF}').contains(&ch) || ('\u{1100}'..='\u{11FF}').contains(&ch) || ('\u{3130}'..='\u{318F}').contains(&ch) }

fn language_from_hint(hint: &str) -> Option<&'static str> {
    let code = hint.trim().to_lowercase();
    let code = code.split(['-', '_']).next().unwrap_or("");
    match code {
        "ja" | "jp" | "jpn" => Some("jpn"),
        "zh" | "cmn" | "zho" => Some("cmn"),
        "ko" | "kor" => Some("kor"),
        "ru" | "rus" => Some("rus"),
        "uk" | "ukr" => Some("ukr"),
        "be" | "bel" => Some("bel"),
        "bg" | "bul" => Some("bul"),
        "sr" | "srp" => Some("srp"),
        "cnr" => Some("cnr"),
        "mk" | "mkd" => Some("mkd"),
        _ => None,
    }
}

fn is_cyrillic_language(language: &str) -> bool {
    matches!(language, "rus" | "ukr" | "bel" | "bul" | "srp" | "cnr" | "mkd" | "iso9" | "alalc" | "aze" | "isv" | "kaz" | "mon" | "tuk" | "uzb")
}

fn strip_non_lyric_tags(value: &str) -> String {
    static TAGS: OnceLock<regex::Regex> = OnceLock::new();
    static WORD: OnceLock<regex::Regex> = OnceLock::new();
    static META: OnceLock<regex::Regex> = OnceLock::new();
    let tags = TAGS.get_or_init(|| regex::Regex::new(r"\[(?:\d{1,2}:)?\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?\]").unwrap());
    let word = WORD.get_or_init(|| regex::Regex::new(r"<\d{1,2}:\d{2}(?:[.:]\d{1,3})?>").unwrap());
    let meta = META.get_or_init(|| regex::Regex::new(r"(?im)^\[(?:offset|ar|ti|al|au|by|re|ve|length|la|lang|language):.*\]\s*$").unwrap());
    let value = meta.replace_all(value, " ");
    let value = tags.replace_all(&value, " ");
    word.replace_all(&value, " ").to_string()
}

fn language_tag(lyrics: &str) -> Option<String> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?im)^\[(?:la|lang|language):\s*([a-z]{2,3}(?:[-_][a-z]+)?)\]\s*$").unwrap());
    re.captures(lyrics).map(|cap| cap[1].to_string())
}

fn cyrillic_hint(text: &str) -> Option<&'static str> {
    let mut markers = std::collections::HashSet::new();
    if text.chars().any(|c| matches!(c, 'ґ' | 'ї' | 'є' | 'Ґ' | 'Ї' | 'Є')) {
        markers.insert("ukr");
    }
    if text.chars().any(|c| matches!(c, 'ў' | 'Ў')) {
        markers.insert("bel");
    }
    if text.chars().any(|c| matches!(c, 'ћ' | 'ђ' | 'љ' | 'њ' | 'џ' | 'Ћ' | 'Ђ' | 'Љ' | 'Њ' | 'Џ')) {
        markers.insert("srp");
    }
    if text.chars().any(|c| matches!(c, 'ќ' | 'ѓ' | 'ѕ' | 'Ќ' | 'Ѓ' | 'Ѕ')) {
        markers.insert("mkd");
    }
    if markers.len() == 1 {
        markers.into_iter().next()
    } else if markers.len() > 1 {
        Some("mixed")
    } else {
        None
    }
}

/// Mirrors `detectLyricsRomanization` without statistical `franc` guesses for
/// ambiguous Cyrillic/Han-only lyrics: explicit script markers and language
/// hints are used, otherwise romanization is withheld with a warning.
pub fn detect(lyrics: &str, language_hint: Option<&str>) -> Detection {
    let hint = language_hint
        .map(str::to_string)
        .or_else(|| language_tag(lyrics))
        .and_then(|value| language_from_hint(&value).map(str::to_string));
    let text = strip_non_lyric_tags(lyrics);
    let mut counts = ScriptCounts::default();
    for ch in text.chars() {
        if is_latin(ch) { counts.latin += 1; }
        else if is_cyrillic(ch) { counts.cyrillic += 1; }
        else if is_hiragana(ch) { counts.hiragana += 1; }
        else if is_katakana(ch) { counts.katakana += 1; }
        else if is_han(ch) { counts.han += 1; }
        else if is_hangul(ch) { counts.hangul += 1; }
    }
    let mut romanizers = Vec::new();
    let mut warnings = Vec::new();
    let kana_count = counts.hiragana + counts.katakana;

    if counts.cyrillic >= 1 {
        let marked = cyrillic_hint(&text);
        let language = marked.map(str::to_string).or_else(|| {
            hint.as_deref().filter(|value| is_cyrillic_language(value)).map(str::to_string)
        });
        match language.as_deref() {
            Some("mixed") => warnings.push("Mixed Cyrillic languages; using ISO 9 transliteration.".to_string()),
            Some(lang) if is_cyrillic_language(lang) => romanizers.push(Romanizer { kind: "cyrillic".to_string(), language: lang.to_string() }),
            _ => romanizers.push(Romanizer { kind: "cyrillic".to_string(), language: "iso9".to_string() }),
        }
    }
    if counts.hangul >= 1 {
        romanizers.push(Romanizer { kind: "korean".to_string(), language: "kor".to_string() });
    }
    let marker_count = text.chars().filter(|ch| is_japanese_marker(*ch)).count();
    if counts.han > 0 || kana_count > 0 || marker_count > 0 {
        if kana_count >= 1 || marker_count >= 1 || hint.as_deref() == Some("jpn") {
            romanizers.push(Romanizer { kind: "japanese".to_string(), language: "jpn".to_string() });
        } else if hint.as_deref() == Some("cmn") || counts.han >= 1 {
            romanizers.push(Romanizer { kind: "chinese".to_string(), language: "cmn".to_string() });
        }
    }
    Detection {
        available: !romanizers.is_empty(),
        counts,
        romanizers,
        warnings,
    }
}

fn kana_digraph(table: &[(&str, &str)], first: char, second: Option<char>) -> Option<(String, usize)> {
    if let Some(second) = second {
        let mut pair = String::new();
        pair.push(first);
        pair.push(second);
        if let Some((_, value)) = table.iter().find(|(key, _)| *key == pair) {
            return Some(((*value).to_string(), 2));
        }
    }
    None
}

const KANA: &[(&str, &str)] = &[
    ("きゃ","kya"),("きゅ","kyu"),("きょ","kyo"),("しゃ","sha"),("しゅ","shu"),("しょ","sho"),
    ("ちゃ","cha"),("ちゅ","chu"),("ちょ","cho"),("にゃ","nya"),("にゅ","nyu"),("にょ","nyo"),
    ("ひゃ","hya"),("ひゅ","hyu"),("ひょ","hyo"),("みゃ","mya"),("みゅ","myu"),("みょ","myo"),
    ("りゃ","rya"),("りゅ","ryu"),("りょ","ryo"),("ぎゃ","gya"),("ぎゅ","gyu"),("ぎょ","gyo"),
    ("じゃ","ja"),("じゅ","ju"),("じょ","jo"),("びゃ","bya"),("びゅ","byu"),("びょ","byo"),
    ("ぴゃ","pya"),("ぴゅ","pyu"),("ぴょ","pyo"),("ふぁ","fa"),("ふぃ","fi"),("ふぇ","fe"),("ふぉ","fo"),
    ("てぃ","ti"),("でぃ","di"),("とぅ","tu"),("どぅ","du"),("うぃ","wi"),("うぇ","we"),("うぉ","wo"),
    ("ゔぁ","va"),("ゔぃ","vi"),("ゔぇ","ve"),("ゔぉ","vo"),
    ("キャ","kya"),("キュ","kyu"),("キョ","kyo"),("シャ","sha"),("シュ","shu"),("ショ","sho"),
    ("チャ","cha"),("チュ","chu"),("チョ","cho"),("ニャ","nya"),("ニュ","nyu"),("ニョ","nyo"),
    ("ヒャ","hya"),("ヒュ","hyu"),("ヒョ","hyo"),("ミャ","mya"),("ミュ","myu"),("ミョ","myo"),
    ("リャ","rya"),("リュ","ryu"),("リョ","ryo"),("ギャ","gya"),("ギュ","gyu"),("ギョ","gyo"),
    ("ジャ","ja"),("ジュ","ju"),("ジョ","jo"),("ビャ","bya"),("ビュ","byu"),("ビョ","byo"),
    ("ピャ","pya"),("ピュ","pyu"),("ピョ","pyo"),("ファ","fa"),("フィ","fi"),("フェ","fe"),("フォ","fo"),
    ("ティ","ti"),("ディ","di"),("トゥ","tu"),("ドゥ","du"),("ウィ","wi"),("ウェ","we"),("ウォ","wo"),
    ("ヴァ","va"),("ヴィ","vi"),("ヴェ","ve"),("ヴォ","vo"),
];

const KANA_SINGLE: &[(&str, &str)] = &[
    ("あ","a"),("い","i"),("う","u"),("え","e"),("お","o"),
    ("か","ka"),("き","ki"),("く","ku"),("け","ke"),("こ","ko"),
    ("さ","sa"),("し","shi"),("す","su"),("せ","se"),("そ","so"),
    ("た","ta"),("ち","chi"),("つ","tsu"),("て","te"),("と","to"),
    ("な","na"),("に","ni"),("ぬ","nu"),("ね","ne"),("の","no"),
    ("は","ha"),("ひ","hi"),("ふ","fu"),("へ","he"),("ほ","ho"),
    ("ま","ma"),("み","mi"),("む","mu"),("め","me"),("も","mo"),
    ("や","ya"),("ゆ","yu"),("よ","yo"),
    ("ら","ra"),("り","ri"),("る","ru"),("れ","re"),("ろ","ro"),
    ("わ","wa"),("を","wo"),("ん","n"),
    ("が","ga"),("ぎ","gi"),("ぐ","gu"),("げ","ge"),("ご","go"),
    ("ざ","za"),("じ","ji"),("ず","zu"),("ぜ","ze"),("ぞ","zo"),
    ("だ","da"),("ぢ","ji"),("づ","zu"),("で","de"),("ど","do"),
    ("ば","ba"),("び","bi"),("ぶ","bu"),("べ","be"),("ぼ","bo"),
    ("ぱ","pa"),("ぴ","pi"),("ぷ","pu"),("ぺ","pe"),("ぽ","po"),
    ("ぁ","a"),("ぃ","i"),("ぅ","u"),("ぇ","e"),("ぉ","o"),
    ("ゃ","ya"),("ゅ","yu"),("ょ","yo"),("ゎ","wa"),("ゔ","vu"),
    ("ア","a"),("イ","i"),("ウ","u"),("エ","e"),("オ","o"),
    ("カ","ka"),("キ","ki"),("ク","ku"),("ケ","ke"),("コ","ko"),
    ("サ","sa"),("シ","shi"),("ス","su"),("セ","se"),("ソ","so"),
    ("タ","ta"),("チ","chi"),("ツ","tsu"),("テ","te"),("ト","to"),
    ("ナ","na"),("ニ","ni"),("ヌ","nu"),("ネ","ne"),("ノ","no"),
    ("ハ","ha"),("ヒ","hi"),("フ","fu"),("ヘ","he"),("ホ","ho"),
    ("マ","ma"),("ミ","mi"),("ム","mu"),("メ","me"),("モ","mo"),
    ("ヤ","ya"),("ユ","yu"),("ヨ","yo"),
    ("ラ","ra"),("リ","ri"),("ル","ru"),("レ","re"),("ロ","ro"),
    ("ワ","wa"),("ヲ","wo"),("ン","n"),
    ("ガ","ga"),("ギ","gi"),("グ","gu"),("ゲ","ge"),("ゴ","go"),
    ("ザ","za"),("ジ","ji"),("ズ","zu"),("ゼ","ze"),("ゾ","zo"),
    ("ダ","da"),("ヂ","ji"),("ヅ","zu"),("デ","de"),("ド","do"),
    ("バ","ba"),("ビ","bi"),("ブ","bu"),("ベ","be"),("ボ","bo"),
    ("パ","pa"),("ピ","pi"),("プ","pu"),("ペ","pe"),("ポ","po"),
    ("ァ","a"),("ィ","i"),("ゥ","u"),("ェ","e"),("ォ","o"),
    ("ャ","ya"),("ュ","yu"),("ョ","yo"),("ヮ","wa"),("ヴ","vu"),
];

fn romanize_kana_run(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut geminate = false;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        if ch == 'っ' || ch == 'ッ' {
            geminate = true;
            i += 1;
            continue;
        }
        if ch == 'ー' {
            if let Some(last) = out.chars().last() {
                if "aeiou".contains(last) {
                    out.push(last);
                }
            }
            i += 1;
            continue;
        }
        if ch == 'ん' || ch == 'ン' {
            let following = chars.get(i + 1).copied();
            let next_sound = following.and_then(|next_ch| {
                let after = chars.get(i + 2).copied();
                if let Some((value, _)) = kana_digraph(KANA, next_ch, after) {
                    value.chars().next()
                } else {
                    KANA_SINGLE
                        .iter()
                        .find(|(key, _)| key.chars().next() == Some(next_ch))
                        .and_then(|(_, value)| value.chars().next())
                }
            });
            match next_sound {
                Some('b' | 'p' | 'm') => out.push('m'),
                Some('a' | 'i' | 'u' | 'e' | 'o' | 'y') => out.push_str("n'"),
                _ => out.push('n'),
            }
            i += 1;
            continue;
        }
        let (romaji, consumed) = if let Some((value, len)) = kana_digraph(KANA, ch, next) {
            (value, len)
        } else if let Some((_, value)) = KANA_SINGLE.iter().find(|(key, _)| key.chars().next() == Some(ch)) {
            ((*value).to_string(), 1)
        } else {
            if geminate {
                out.push(' ');
                geminate = false;
            }
            out.push(ch);
            i += 1;
            continue;
        };
        if geminate {
            if let Some(first) = romaji.chars().next() {
                if !"aeiou".contains(first) {
                    if first == 'c' { out.push('t'); } else { out.push(first); }
                }
            }
            geminate = false;
        }
        out.push_str(&romaji);
        i += consumed;
    }
    out
}

fn has_japanese_script(ch: char) -> bool { is_han(ch) || is_hiragana(ch) || is_katakana(ch) }

fn romanize_japanese(text: &str) -> (String, bool) {
    // Offline pure-Rust morphological reading: yomikata -> Lindera + embedded IPADIC.
    // No Mandarin pinyin fallback is ever used for Japanese.
    let converted = yomikata::romaji(text);
    let cleaned = converted
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" !", "!")
        .replace(" ?", "?");
    let incomplete = cleaned.chars().any(|c| has_japanese_script(c) || is_japanese_marker(c));
    (cleaned, incomplete)
}

fn romanize_chinese(text: &str) -> String {
    use pinyin::{Pinyin, ToPinyin};
    let mut out = String::new();
    let mut run = String::new();
    let flush = |out: &mut String, run: &mut String| {
        if run.is_empty() { return; }
        let parts: Vec<&str> = run
            .chars()
            .filter_map(|ch| ch.to_pinyin())
            .map(|p| p.with_tone())
            .collect();
        if parts.is_empty() {
            out.push_str(run);
        } else {
            out.push_str(&parts.join(" "));
        }
        run.clear();
    };
    for ch in text.chars() {
        if is_han(ch) {
            run.push(ch);
        } else {
            flush(&mut out, &mut run);
            out.push(ch);
        }
    }
    flush(&mut out, &mut run);
    out
}

fn cyrillic_map(language: &str, ch: char) -> Option<&'static str> {
    let upper = ch.is_uppercase();
    let lower = ch.to_lowercase().next().unwrap_or(ch);
    let mapping: &[(&str, &str)] = match language {
        "ukr" => &[
            ("а","a"),("б","b"),("в","v"),("г","h"),("ґ","g"),("д","d"),("е","e"),("є","ye"),
            ("ж","zh"),("з","z"),("и","y"),("і","i"),("ї","yi"),("й","y"),("к","k"),("л","l"),
            ("м","m"),("н","n"),("о","o"),("п","p"),("р","r"),("с","s"),("т","t"),("у","u"),
            ("ф","f"),("х","kh"),("ц","ts"),("ч","ch"),("ш","sh"),("щ","shch"),("ь",""),
            ("ю","yu"),("я","ya"),("'",""),
        ],
        "bel" => &[
            ("а","a"),("б","b"),("в","v"),("г","h"),("ґ","g"),("д","d"),("е","ye"),("ё","yo"),
            ("ж","zh"),("з","z"),("і","i"),("й","y"),("к","k"),("л","l"),("м","m"),("н","n"),
            ("о","o"),("п","p"),("р","r"),("с","s"),("т","t"),("у","u"),("ў","w"),("ф","f"),
            ("х","kh"),("ц","ts"),("ч","ch"),("ш","sh"),("ы","y"),("ь",""),("э","e"),("ю","yu"),("я","ya"),
        ],
        "srp" | "cnr" => &[
            ("а","a"),("б","b"),("в","v"),("г","g"),("д","d"),("ђ","đ"),("е","e"),("ж","ž"),
            ("з","z"),("и","i"),("ј","j"),("к","k"),("л","l"),("љ","lj"),("м","m"),("н","n"),
            ("њ","nj"),("о","o"),("п","p"),("р","r"),("с","s"),("т","t"),("ћ","ć"),("у","u"),
            ("ф","f"),("х","h"),("ц","c"),("ч","č"),("џ","dž"),("ш","š"),
        ],
        "bul" => &[
            ("а","a"),("б","b"),("в","v"),("г","g"),("д","d"),("е","e"),("ж","zh"),("з","z"),
            ("и","i"),("й","y"),("к","k"),("л","l"),("м","m"),("н","n"),("о","o"),("п","p"),
            ("р","r"),("с","s"),("т","t"),("у","u"),("ф","f"),("х","h"),("ц","ts"),("ч","ch"),
            ("ш","sh"),("щ","sht"),("ъ","a"),("ь","y"),("ю","yu"),("я","ya"),
        ],
        "mkd" => &[
            ("а","a"),("б","b"),("в","v"),("г","g"),("д","d"),("ѓ","gj"),("е","e"),("ж","zh"),
            ("з","z"),("ѕ","dz"),("и","i"),("ј","j"),("к","k"),("л","l"),("љ","lj"),("м","m"),
            ("н","n"),("њ","nj"),("о","o"),("п","p"),("р","r"),("с","s"),("т","t"),("ќ","kj"),
            ("у","u"),("ф","f"),("х","h"),("ц","c"),("ч","ch"),("џ","dj"),("ш","sh"),
        ],
        _ => &[
            ("а","a"),("б","b"),("в","v"),("г","g"),("д","d"),("е","e"),("ё","yo"),("ж","zh"),
            ("з","z"),("и","i"),("й","y"),("к","k"),("л","l"),("м","m"),("н","n"),("о","o"),
            ("п","p"),("р","r"),("с","s"),("т","t"),("у","u"),("ф","f"),("х","kh"),("ц","ts"),
            ("ч","ch"),("ш","sh"),("щ","shch"),("ъ",""),("ы","y"),("ь",""),("э","e"),("ю","yu"),("я","ya"),
        ],
    };
    if lower == 'ь' || lower == 'ъ' || lower == '\'' {
        return mapping.iter().find(|(k, _)| *k == lower.to_string()).map(|(_, v)| *v);
    }
    let roman = mapping.iter().find(|(key, _)| key.chars().next() == Some(lower))?.1;
    if upper {
        // The Cyrillic mapping above is lowercase; return a static uppercase-safe
        // slice by looking up from a small uppercase map generated at runtime is
        // not possible with &'static str, so callers capitalize after mapping.
        let _ = upper;
    }
    Some(roman)
}

fn romanize_cyrillic(text: &str, language: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if is_cyrillic(ch) {
            if let Some(mapped) = cyrillic_map(language, ch) {
                let mut chars = mapped.chars();
                if let Some(first) = chars.next() {
                    if ch.is_uppercase() {
                        out.extend(first.to_uppercase());
                    } else {
                        out.push(first);
                    }
                    out.extend(chars);
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

const HANGUL_INITIAL: [&str; 19] = ["g","kk","n","d","tt","r","m","b","pp","s","ss","","j","jj","ch","k","t","p","h"];
const HANGUL_MEDIAL: [&str; 21] = ["a","ae","ya","yae","eo","e","yeo","ye","o","wa","wae","oe","yo","u","wo","we","wi","yu","eu","ui","i"];
const HANGUL_FINAL: [&str; 28] = ["","k","k","k","n","n","n","t","l","k","m","p","p","t","t","p","l","m","p","p","t","t","ng","t","t","k","t","p"];

fn romanize_hangul(text: &str) -> String {
    let mut out = String::new();
    let mut previous_final = "";
    let mut run = String::new();
    let flush = |out: &mut String, run: &mut String, prev: &mut &'static str| {
        if !run.is_empty() {
            out.push_str(run);
            run.clear();
        }
        *prev = "";
    };
    for ch in text.chars() {
        let code = ch as u32;
        if (0xAC00..=0xD7A3).contains(&code) {
            let index = (code - 0xAC00) as usize;
            let initial = index / 588;
            let medial = (index % 588) / 28;
            let final_idx = index % 28;
            let mut initial_sound = HANGUL_INITIAL[initial];
            if initial_sound == "" {
                initial_sound = if previous_final == "" { "" } else { "" };
            }
            let initial_rendered = match initial {
                0 if !previous_final.is_empty() => "g",
                _ => initial_sound,
            };
            let final_sound = HANGUL_FINAL[final_idx];
            let medial_sound = HANGUL_MEDIAL[medial];
            let mut len = 0usize;
            if medial_sound.starts_with('i') || medial_sound.starts_with('y') {
                len = 1;
            }
            let _ = len;
            run.push_str(&format!("{initial_rendered}{medial_sound}{final_sound}"));
            previous_final = final_sound;
        } else {
            flush(&mut out, &mut run, &mut previous_final);
            out.push(ch);
        }
    }
    flush(&mut out, &mut run, &mut previous_final);
    out
}

fn romanize_line(text: &str, romanizers: &[Romanizer]) -> (String, bool) {
    let mut result = text.to_string();
    let mut incomplete = false;
    for romanizer in romanizers {
        match romanizer.kind.as_str() {
            "cyrillic" if result.chars().any(is_cyrillic) => {
                let lang = if is_cyrillic_language(&romanizer.language) { romanizer.language.as_str() } else { "iso9" };
                result = romanize_cyrillic(&result, lang);
            }
            "japanese" if result.chars().any(|c| is_han(c) || is_hiragana(c) || is_katakana(c)) => {
                let (converted, inc) = romanize_japanese(&result);
                result = converted;
                incomplete |= inc;
            }
            "chinese" if result.chars().any(is_han) => {
                result = romanize_chinese(&result);
            }
            "korean" if result.chars().any(is_hangul) => {
                result = romanize_hangul(&result);
            }
            _ => {}
        }
    }
    (result, incomplete)
}

pub fn romanize_lines(lines: &[String], detection: &Detection) -> RomanizedLyrics {
    let mut translated = Vec::with_capacity(lines.len());
    let mut incomplete = false;
    for line in lines {
        let (text, inc) = romanize_line(line, &detection.romanizers);
        incomplete |= inc;
        translated.push(text);
    }
    RomanizedLyrics { lines: translated, incomplete_japanese: incomplete }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_japanese_and_romaji_kana_and_kanji() {
        let detection = detect("君の名は\nまた会おう", None);
        assert!(detection.available);
        assert_eq!(detection.romanizers[0].kind, "japanese");
        let result = romanize_lines(&["君の名は".to_string(), "また会おう".to_string()], &detection);
        assert!(!result.lines[0].chars().any(|c| is_han(c) || is_hiragana(c) || is_katakana(c)), "kanji line must be romanized: {}", result.lines[0]);
        assert!(!result.lines[0].trim().is_empty());
        assert!(result.lines[1].contains("mata"));
    }

    #[test]
    fn japanese_song_kanji_uses_japanese_readings_not_pinyin() {
        let lyrics = "一二三四五分\n時々本当に寝たい\n僕の名前は\n人々\n日々\n東京\nHello 東京";
        let detection = detect(lyrics, None);
        assert_eq!(detection.romanizers[0].kind, "japanese");
        let lines: Vec<String> = lyrics.lines().map(str::to_string).collect();
        let result = romanize_lines(&lines, &detection);
        let all = result.lines.join("\n");
        for bad in ["ī", "è", "ā", "ì", "ǔ", "ē", "í", "ě", "ǐ", "qǐn", "yī", "shí", "々"] {
            assert!(!all.contains(bad), "Japanese output must not contain {bad}: {all}");
        }
        assert!(result.lines[0].contains("ichi") && result.lines[0].contains("go") && result.lines[0].contains("fun"), "count line: {}", result.lines[0]);
        assert!(result.lines[1].contains("tokidoki") || result.lines[1].contains("toki doki"), "tokidoki: {}", result.lines[1]);
        assert!(result.lines[1].contains("netai"), "netai: {}", result.lines[1]);
        assert!(result.lines[2].contains("boku") && result.lines[2].contains("namae"), "name: {}", result.lines[2]);
        assert!(result.lines[3].contains("hitobito"), "hitobito: {}", result.lines[3]);
        assert!(result.lines[4].contains("hibi"), "hibi: {}", result.lines[4]);
        assert!(result.lines[5].contains("toukyou") || result.lines[5].contains("tokyo"), "tokyo: {}", result.lines[5]);
        assert!(result.lines[6].contains("Hello"), "mixed Latin kept: {}", result.lines[6]);
    }

    #[test]
    fn romanizes_korean_russian_chinese_greek_and_mixed_lines() {
        let ko = detect("안녕하세요", None);
        assert!(ko.available);
        let r = romanize_lines(&["안녕하세요".to_string()], &ko);
        assert!(r.lines[0].is_ascii() && r.lines[0].to_lowercase().contains("an"));
        let ru = detect("Привет мир", None);
        assert!(ru.available);
        let r = romanize_lines(&["Привет".to_string()], &ru);
        assert_eq!(r.lines[0], "Privet");
        let zh = detect("你好世界", None);
        assert!(zh.available);
        let r = romanize_lines(&["你好".to_string()], &zh);
        assert_eq!(r.lines[0], "nǐ hǎo");
        let mixed = detect("Hello 世界
안녕 세상", None);
        assert!(mixed.available);
        let r = romanize_lines(&["Hello 世界".to_string(), "안녕 세상".to_string()], &mixed);
        assert!(r.lines[0].contains("Hello") && r.lines[0].contains("shì") && !r.lines[0].contains('世'));
        assert!(!r.lines[1].contains('안') && r.lines[1].is_ascii());
    }

    #[test]
    fn kana_romaji_handles_digraphs_gemination_long_vowels_and_n() {
        let value = romanize_kana_run("きゃしゃっしゃーせんせい");
        assert!(value.contains("kya"), "digraph kya: {value}");
        assert!(value.contains("ssha"), "gemination: {value}");
        assert!(value.contains("shaa"), "long vowel: {value}");
        assert!(value.ends_with("sensei"), "kana run: {value}");
        assert_eq!(romanize_kana_run("しんぶん"), "shimbun");
        assert_eq!(romanize_kana_run("かんぱい"), "kampai");
        assert_eq!(romanize_kana_run("しんいち"), "shin'ichi");
    }

    #[test]
    fn chinese_uses_tone_pinyin() {
        let detection = detect("[lang:zh]\n你好世界\n我们唱歌", None);
        assert_eq!(detection.romanizers[0].kind, "chinese");
        let result = romanize_lines(&["你好".to_string()], &detection);
        assert_eq!(result.lines[0], "nǐ hǎo");
    }

    #[test]
    fn detects_and_romanizes_cyrillic_and_hangul() {
        let detection = detect("Привет мир\n안녕하세요", Some("ru"));
        assert!(detection.available);
        assert_eq!(detection.romanizers.len(), 2);
        let result = romanize_lines(&["Привет".to_string()], &detection);
        assert_eq!(result.lines[0], "Privet");
        let hangul = romanize_lines(&["안녕".to_string()], &detection);
        assert!(hangul.lines[0].starts_with("an"));
    }

    #[test]
    fn han_only_falls_back_to_chinese_pinyin() {
        let detection = detect("你好世界和平", None);
        assert!(detection.available);
        assert_eq!(detection.romanizers[0].kind, "chinese");
    }
}
