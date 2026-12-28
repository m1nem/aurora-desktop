use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordTiming {
    pub text: String,
    pub trailing_space: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub id: String,
    pub time: f64,
    pub end_time: f64,
    pub text: String,
    pub words: Vec<WordTiming>,
    pub is_instrumental: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedLyrics {
    pub lines: Vec<LyricLine>,
    pub is_estimated: bool,
}

fn parse_timestamp(min: &str, sec: &str, frac: Option<&str>) -> f64 {
    let mins: f64 = min.parse().unwrap_or(0.0);
    let secs: f64 = sec.parse().unwrap_or(0.0);
    let ms: f64 = match frac {
        None => 0.0,
        Some(value) => {
            let padded: String = format!("{value:0<3}").chars().take(3).collect();
            padded.parse().unwrap_or(0.0)
        }
    };
    mins * 60.0 + secs + ms / 1000.0
}

fn is_meta_tag(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    for key in ["ar", "ti", "al", "au", "by", "re", "ve", "length", "la", "lang", "language"] {
        let prefix = format!("[{key}:");
        if lower.starts_with(&prefix) && lower.ends_with(']') {
            return true;
        }
    }
    false
}

fn offset_tag(line: &str) -> Option<f64> {
    let lower = line.to_ascii_lowercase();
    if !lower.starts_with("[offset:") || !lower.ends_with(']') {
        return None;
    }
    let value = line[8..line.len() - 1].trim().parse::<f64>().ok()?;
    Some(value / 1000.0)
}

fn strip_line_tags(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' {
            let mut buf = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == ']' {
                    closed = true;
                    break;
                }
                buf.push(next);
            }
            if closed && parse_line_tag(&buf).is_some() {
                continue;
            }
            out.push('[');
            out.push_str(&buf);
            if closed {
                out.push(']');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_line_tag(tag: &str) -> Option<f64> {
    let (min, rest) = tag.split_once(':')?;
    if min.is_empty() || min.len() > 2 || !min.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (sec, frac) = match rest.split_once(['.', ':']) {
        Some((sec, frac)) => (sec, Some(frac)),
        None => (rest, None),
    };
    if sec.len() != 2 || !sec.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(frac) = frac {
        if frac.is_empty() || frac.len() > 3 || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
    }
    Some(parse_timestamp(min, sec, frac))
}

fn line_tags(line: &str) -> Vec<f64> {
    let mut tags = Vec::new();
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'[' {
            if let Some(end) = line[index + 1..].find(']') {
                let tag = &line[index + 1..index + 1 + end];
                if let Some(time) = parse_line_tag(tag) {
                    tags.push(time);
                    index += end + 2;
                    continue;
                }
            }
        }
        index += 1;
    }
    tags
}

fn strip_word_tags(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            if let Some(end) = chars[i + 1..].iter().position(|c| *c == '>') {
                let tag: String = chars[i + 1..i + 1 + end].iter().collect();
                if parse_line_tag(&tag).is_some() {
                    i += end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out.trim().to_string()
}

fn parse_enhanced_words(body: &str, line_start: f64, line_end: f64) -> Option<Vec<WordTiming>> {
    let mut matches: Vec<(f64, String)> = Vec::new();
    let bytes = body.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'<' {
            if let Some(end) = body[index + 1..].find('>') {
                let tag = &body[index + 1..index + 1 + end];
                if let Some(time) = parse_line_tag(tag) {
                    let rest_start = index + end + 2;
                    let rest = &body[rest_start..];
                    let next_lt = rest.find('<').unwrap_or(rest.len());
                    let text = rest[..next_lt].to_string();
                    matches.push((time, text));
                    index = rest_start + next_lt;
                    continue;
                }
            }
        }
        index += 1;
    }
    if matches.is_empty() {
        return None;
    }
    let mut items = Vec::new();
    for i in 0..matches.len() {
        let (start, raw) = &matches[i];
        let next_start = matches.get(i + 1).map(|(t, _)| *t).unwrap_or(line_end);
        let trimmed = raw.trim_end();
        let mut split = trimmed.splitn(2, char::is_whitespace);
        let word = split.next().unwrap_or("").to_string();
        if word.is_empty() {
            continue;
        }
        let trailing = raw[word.len()..].to_string();
        let trailing_space = if trailing.is_empty() { " ".to_string() } else { trailing };
        items.push(WordTiming {
            text: word,
            trailing_space,
            start: *start,
            end: next_start.max(*start + 0.06),
        });
    }
    if items.is_empty() { None } else { Some(items) }
}

pub fn estimate_word_timings(text: &str, line_start: f64, raw_line_end: f64) -> Vec<WordTiming> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut tokens: Vec<&str> = Vec::new();
    let mut start = 0;
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            tokens.push(&trimmed[start..i]);
            start = i;
        } else {
            i += 1;
        }
    }
    if start < trimmed.len() {
        tokens.push(&trimmed[start..]);
    }
    let non_space_chars = trimmed.chars().filter(|c| !c.is_whitespace()).count();
    let word_count = tokens.len();
    let raw_gap = (raw_line_end - line_start).max(0.3);
    let natural_span = 1.0_f64.max(non_space_chars as f64 * 0.125 + word_count as f64 * 0.14);
    let effective = if raw_gap > natural_span * 1.8 && raw_gap > 4.2 {
        (raw_gap * 0.85).min(natural_span * 1.4)
    } else {
        raw_gap * 0.96
    };
    let weights: Vec<f64> = tokens
        .iter()
        .map(|token| {
            let clean = token.trim();
            let core_len = clean
                .chars()
                .filter(|c| c.is_alphanumeric())
                .count()
                .max(1) as f64;
            let mut groups = 0usize;
            let mut in_vowel = false;
            for ch in clean.chars() {
                let vowel = "aeiouyąęóAEIOUYĄĘÓàáâãäåèéêëìíîïòôõöùúûü".contains(ch);
                if vowel && !in_vowel {
                    groups += 1;
                }
                in_vowel = vowel;
            }
            let punct = if clean.ends_with(['.', '!', '?', '…']) {
                0.85
            } else if clean.ends_with([',', ';', ':', '-', '—']) {
                0.45
            } else {
                0.0
            };
            (core_len * 0.7 + groups as f64 * 0.6 + punct).max(0.55)
        })
        .collect();
    let total: f64 = weights.iter().sum::<f64>().max(1.0);
    let mut cursor = line_start;
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| {
            let (word, trailing) = match token.find(char::is_whitespace) {
                Some(pos) => (&token[..pos], &token[pos..]),
                None => (*token, " "),
            };
            let slice = (weights[index] / total) * effective;
            let start = cursor;
            let end = if index == tokens.len() - 1 {
                line_start + effective
            } else {
                cursor + slice
            };
            cursor = end;
            WordTiming {
                text: word.to_string(),
                trailing_space: trailing.to_string(),
                start,
                end: end.max(start + 0.05),
            }
        })
        .collect()
}

/// Mirrors `parseLyricsWithWordSync` in `src/components/LyricsView.tsx`.
pub fn parse_lyrics(raw: &str, total_duration: f64) -> ParsedLyrics {
    if raw.trim().is_empty() {
        return ParsedLyrics { lines: Vec::new(), is_estimated: false };
    }
    let mut offset = 0.0;
    let mut timed: Vec<(f64, String)> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(value) = offset_tag(trimmed) {
            offset = value;
            continue;
        }
        if is_meta_tag(trimmed) {
            continue;
        }
        let tags = line_tags(trimmed);
        if !tags.is_empty() {
            let body = strip_line_tags(trimmed).trim().to_string();
            for tag in tags {
                timed.push(((tag + offset).max(0.0), body.clone()));
            }
        } else {
            plain.push(trimmed.to_string());
        }
    }
    if !timed.is_empty() {
        timed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut lines = Vec::with_capacity(timed.len());
        for (i, (time, body)) in timed.iter().enumerate() {
            let next = timed
                .get(i + 1)
                .map(|(t, _)| *t)
                .unwrap_or_else(|| {
                    if total_duration > *time {
                        total_duration
                    } else {
                        time + 4.5
                    }
                });
            let clean = strip_word_tags(body);
            let instrumental = clean.is_empty()
                || clean.chars().all(|c| "♪♫•·-~".contains(c));
            let display = if instrumental { "♪  •  •  •".to_string() } else { clean };
            let enhanced = if instrumental { None } else { parse_enhanced_words(body, *time, next) };
            let words = if instrumental {
                Vec::new()
            } else {
                enhanced.unwrap_or_else(|| estimate_word_timings(&display, *time, next))
            };
            lines.push(LyricLine {
                id: format!("lrc-{i}-{time:.3}"),
                time: *time,
                end_time: next.max(time + 0.25),
                text: display,
                words,
                is_instrumental: instrumental,
            });
        }
        return ParsedLyrics { lines, is_estimated: false };
    }
    if !plain.is_empty() {
        let safe = if total_duration > 5.0 { total_duration } else { plain.len() as f64 * 3.5 };
        let intro = 2.0_f64.min(safe * 0.04);
        let usable = (plain.len() as f64 * 1.5).max(safe - intro * 1.5);
        let weights: Vec<f64> = plain.iter().map(|line| line.chars().count().max(4) as f64).collect();
        let total: f64 = weights.iter().sum::<f64>().max(1.0);
        let mut cursor = intro;
        let mut lines = Vec::new();
        for (idx, text) in plain.iter().enumerate() {
            let span = weights[idx] / total * usable;
            let start = cursor;
            let end = cursor + span;
            cursor = end;
            lines.push(LyricLine {
                id: format!("plain-{idx}"),
                time: start,
                end_time: end,
                text: text.clone(),
                words: estimate_word_timings(text, start, end),
                is_instrumental: false,
            });
        }
        return ParsedLyrics { lines, is_estimated: true };
    }
    ParsedLyrics { lines: Vec::new(), is_estimated: false }
}

#[cfg(test)]
mod tests {
    use super::{parse_lyrics, estimate_word_timings};

    #[test]
    fn parses_lrc_with_offset_and_enhanced_words() {
        let raw = "[offset:500]\n[00:01.00]<00:01.00>Hello <00:01.50>world\n[00:03.00]Line two";
        let parsed = parse_lyrics(raw, 10.0);
        assert_eq!(parsed.lines.len(), 2);
        assert!((parsed.lines[0].time - 1.5).abs() < 0.001);
        assert_eq!(parsed.lines[0].words.len(), 2);
        assert_eq!(parsed.lines[0].words[0].text, "Hello");
    }

    #[test]
    fn estimates_plain_lines() {
        let parsed = parse_lyrics("one\ntwo\nthree", 12.0);
        assert!(parsed.is_estimated);
        assert_eq!(parsed.lines.len(), 3);
        assert!(parsed.lines[0].time < parsed.lines[1].time);
        let words = estimate_word_timings("hello world", 1.0, 3.0);
        assert_eq!(words.len(), 2);
        assert!(words[1].start >= words[0].start);
    }
}
