//! Pure-Rust German Kölner Phonetik, ASCII Soundex, phonetic similarity, WER, and transcript confusion diff helpers.

use crate::parse::normalize::fold_umlaut;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub(crate) struct VocabTarget {
    pub canonical: String,
    pub folded: String,
    pub cologne: String,
    pub soundex: String,
}

/// German Kölner Phonetik (Hans Joachim Postel, 1969) — ideal for German ASR homophones.
pub fn cologne_phonetic(word: &str) -> String {
    let chars: Vec<char> = word.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphabetic()).collect();
    if chars.is_empty() {
        return String::new();
    }
    let mut codes = String::with_capacity(chars.len());
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|j| chars.get(j).copied());
        let next = chars.get(i + 1).copied();
        let digit = match c {
            'a' | 'e' | 'i' | 'j' | 'o' | 'u' | 'y' => '0',
            'h' => continue,
            'b' => '1',
            'p' => {
                if next == Some('h') {
                    '3'
                } else {
                    '1'
                }
            }
            'd' | 't' => {
                if matches!(next, Some('c' | 's' | 'z')) {
                    '8'
                } else {
                    '2'
                }
            }
            'f' | 'v' | 'w' => '3',
            'g' | 'k' | 'q' => '4',
            'c' => {
                if i == 0 {
                    if matches!(next, Some('a' | 'h' | 'k' | 'l' | 'o' | 'q' | 'r' | 'u' | 'x')) {
                        '4'
                    } else {
                        '8'
                    }
                } else if matches!(prev, Some('s' | 'z')) {
                    '8'
                } else if matches!(next, Some('a' | 'h' | 'k' | 'o' | 'q' | 'u' | 'x')) {
                    '4'
                } else {
                    '8'
                }
            }
            'x' => {
                if !matches!(prev, Some('c' | 'k' | 'q')) {
                    codes.push('4');
                }
                '8'
            }
            'l' => '5',
            'm' | 'n' => '6',
            'r' => '7',
            's' | 'z' => '8',
            _ => continue,
        };
        if !codes.ends_with(digit) {
            codes.push(digit);
        }
    }
    let mut out = String::with_capacity(codes.len());
    for (idx, ch) in codes.chars().enumerate() {
        if idx == 0 || ch != '0' {
            out.push(ch);
        }
    }
    out
}

pub fn ascii_soundex(word: &str) -> String {
    let bytes: Vec<char> = word.to_ascii_uppercase().chars().filter(|c| c.is_ascii_alphabetic()).collect();
    if bytes.is_empty() {
        return String::new();
    }
    let map = |c: char| match c {
        'B' | 'F' | 'P' | 'V' => Some('1'),
        'C' | 'G' | 'J' | 'K' | 'Q' | 'S' | 'X' | 'Z' => Some('2'),
        'D' | 'T' => Some('3'),
        'L' => Some('4'),
        'M' | 'N' => Some('5'),
        'R' => Some('6'),
        _ => None,
    };
    let mut out = String::with_capacity(4);
    out.push(bytes[0]);
    let mut last = map(bytes[0]);
    for &c in &bytes[1..] {
        let code = map(c);
        if let Some(ch) = code {
            if code != last {
                out.push(ch);
                if out.len() == 4 {
                    break;
                }
            }
        }
        last = code;
    }
    while out.len() < 4 {
        out.push('0');
    }
    out
}

/// Combined German Cologne-Phonetic + Soundex + Levenshtein similarity in `[0.0, 1.0]`.
pub fn phonetic_similarity(a_folded: &str, b_folded: &str) -> f32 {
    if a_folded == b_folded {
        return 1.0;
    }
    let lev = strsim::normalized_levenshtein(a_folded, b_folded) as f32;
    let ca = cologne_phonetic(a_folded);
    let cb = cologne_phonetic(b_folded);
    let col = if !ca.is_empty() && !cb.is_empty() {
        if ca == cb {
            1.0
        } else {
            strsim::normalized_levenshtein(&ca, &cb) as f32
        }
    } else {
        0.0
    };
    let sdx = if ascii_soundex(a_folded) == ascii_soundex(b_folded) { 1.0 } else { 0.0 };
    0.55 * col.max(sdx) + 0.45 * lev
}

pub(crate) fn best_unique_phonetic_match(word_folded: &str, vocab: &[VocabTarget]) -> Option<(String, f32)> {
    let w_col = cologne_phonetic(word_folded);
    let w_sdx = ascii_soundex(word_folded);
    let mut best: Option<(&VocabTarget, f32)> = None;
    let mut second: f32 = 0.0;
    for v in vocab {
        if (v.folded.len() as isize - word_folded.len() as isize).abs() > 3 {
            continue;
        }
        let lev = strsim::normalized_levenshtein(word_folded, &v.folded) as f32;
        if lev < 0.55 {
            continue;
        }
        let col = if w_col == v.cologne && !w_col.is_empty() { 1.0 } else { strsim::normalized_levenshtein(&w_col, &v.cologne) as f32 };
        let sdx = if w_sdx == v.soundex { 1.0 } else { 0.0 };
        let score = 0.55 * col.max(sdx) + 0.45 * lev;
        if score > best.map(|(_, s)| s).unwrap_or(0.0) {
            second = best.map(|(_, s)| s).unwrap_or(0.0);
            best = Some((v, score));
        } else if score > second {
            second = score;
        }
    }
    let (winner, score) = best?;
    if score >= 0.84 && (score - second) >= 0.06 {
        Some((winner.canonical.clone(), score))
    } else {
        None
    }
}

/// Standard Word Error Rate (WER) in `[0.0, 1.0+]` between hypothesis and reference.
pub fn word_error_rate(hypothesis: &str, reference: &str) -> f32 {
    let hyp: Vec<String> = hypothesis.split_whitespace().map(fold_umlaut).filter(|s| !s.is_empty()).collect();
    let rref: Vec<String> = reference.split_whitespace().map(fold_umlaut).filter(|s| !s.is_empty()).collect();
    if rref.is_empty() {
        return if hyp.is_empty() { 0.0 } else { 1.0 };
    }
    let mut prev: Vec<usize> = (0..=hyp.len()).collect();
    let mut curr = vec![0usize; hyp.len() + 1];
    for (i, r) in rref.iter().enumerate() {
        curr[0] = i + 1;
        for (j, h) in hyp.iter().enumerate() {
            let cost = usize::from(r != h);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    (prev[hyp.len()] as f32 / rref.len() as f32 * 1000.0).round() / 1000.0
}

pub(crate) fn extract_word_confusions(raw: &str, corrected: &str) -> Vec<(String, String)> {
    let r_toks: Vec<&str> = raw.split_whitespace().map(|w| split_punct(w).1).filter(|w| !w.is_empty()).collect();
    let c_toks: Vec<&str> = corrected.split_whitespace().map(|w| split_punct(w).1).filter(|w| !w.is_empty()).collect();
    let mut pairs = Vec::new();
    let mut seen = HashSet::new();
    if r_toks.len() == c_toks.len() {
        for (r, c) in r_toks.iter().zip(c_toks.iter()) {
            if fold_umlaut(r) != fold_umlaut(c) && r.chars().count() >= 3 && c.chars().count() >= 3 && seen.insert(fold_umlaut(r)) {
                pairs.push(((*r).to_string(), (*c).to_string()));
            }
        }
        return pairs;
    }
    let c_set: HashSet<String> = c_toks.iter().map(|w| fold_umlaut(w)).collect();
    let r_set: HashSet<String> = r_toks.iter().map(|w| fold_umlaut(w)).collect();
    let missing_targets: Vec<&str> = c_toks.iter().copied().filter(|w| !r_set.contains(&fold_umlaut(w))).collect();
    for target in missing_targets {
        let t_fold = fold_umlaut(target);
        let mut matched_bigram = false;
        for win in r_toks.windows(2) {
            let joined = format!("{}{}", fold_umlaut(win[0]), fold_umlaut(win[1]));
            if phonetic_similarity(&joined, &t_fold) >= 0.85 {
                let heard = format!("{} {}", win[0], win[1]);
                if seen.insert(fold_umlaut(&heard)) {
                    pairs.push((heard, target.to_string()));
                    matched_bigram = true;
                    break;
                }
            }
        }
        if matched_bigram {
            continue;
        }
        for &r in &r_toks {
            if c_set.contains(&fold_umlaut(r)) || r.chars().count() < 3 {
                continue;
            }
            if phonetic_similarity(&fold_umlaut(r), &t_fold) >= 0.72 && seen.insert(fold_umlaut(r)) {
                pairs.push((r.to_string(), target.to_string()));
                break;
            }
        }
    }
    pairs
}

pub(crate) fn replace_word_boundary(text: &str, needle: &str, replacement: &str) -> Option<String> {
    let needle_parts: Vec<String> = needle.split_whitespace().map(fold_umlaut).collect();
    if needle_parts.is_empty() {
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < needle_parts.len() {
        return None;
    }
    let mut out = Vec::with_capacity(words.len());
    let mut i = 0usize;
    let mut changed = false;
    while i < words.len() {
        if i + needle_parts.len() <= words.len() {
            let matches = (0..needle_parts.len()).all(|k| {
                let (_, core, _) = split_punct(words[i + k]);
                fold_umlaut(core) == needle_parts[k]
            });
            if matches {
                let (lead, _, _) = split_punct(words[i]);
                let (_, _, trail) = split_punct(words[i + needle_parts.len() - 1]);
                out.push(format!("{lead}{replacement}{trail}"));
                i += needle_parts.len();
                changed = true;
                continue;
            }
        }
        out.push(words[i].to_string());
        i += 1;
    }
    changed.then(|| out.join(" "))
}

pub(crate) fn split_punct(token: &str) -> (&str, &str, &str) {
    let lead_end = token.find(|c: char| c.is_alphanumeric()).unwrap_or(token.len());
    let trail_start = token
        .rfind(|c: char| c.is_alphanumeric())
        .map(|i| i + token[i..].chars().next().map(char::len_utf8).unwrap_or(1))
        .unwrap_or(lead_end);
    if lead_end >= trail_start {
        (token, "", "")
    } else {
        (&token[..lead_end], &token[lead_end..trail_start], &token[trail_start..])
    }
}

/// Inverse Text Normalization (ITN) for spoken percentages so display text shows crisp `100%` / `50%`
/// (e.g. `"auf einhundert Prozent"` → `"auf 100%"`, `"auf 50 Prozent"` → `"auf 50%"`).
pub fn normalize_spoken_percents(input: &str, language: &str) -> String {
    let words: Vec<&str> = input.split_whitespace().collect();
    if words.len() < 2 {
        return input.to_string();
    }
    let is_de = language.to_ascii_lowercase().starts_with("de");
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut i = 0usize;
    while i < words.len() {
        if i + 1 < words.len() {
            let (lead, num_core, _) = split_punct(words[i]);
            let (_, unit_core, trail) = split_punct(words[i + 1]);
            let is_pct = if is_de { unit_core.eq_ignore_ascii_case("prozent") } else { unit_core.eq_ignore_ascii_case("percent") };
            if is_pct {
                if let Some(n) = parse_spoken_percent_number(num_core, is_de) {
                    out.push(format!("{lead}{n}%{trail}"));
                    i += 2;
                    continue;
                }
            }
        }
        out.push(words[i].to_string());
        i += 1;
    }
    out.join(" ")
}

fn parse_spoken_percent_number(raw: &str, is_de: bool) -> Option<u32> {
    if let Ok(n) = raw.parse::<u32>() {
        return (n <= 100).then_some(n);
    }
    let low = raw.to_lowercase();
    if is_de {
        match low.as_str() {
            "null" => Some(0),
            "fünf" | "fuenf" => Some(5),
            "zehn" => Some(10),
            "fünfzehn" | "fuenfzehn" => Some(15),
            "zwanzig" => Some(20),
            "fünfundzwanzig" | "fuenfundzwanzig" => Some(25),
            "dreißig" | "dreissig" => Some(30),
            "vierzig" => Some(40),
            "fünfzig" | "fuenfzig" => Some(50),
            "sechzig" => Some(60),
            "siebzig" => Some(70),
            "fünfundsiebzig" | "fuenfundsiebzig" => Some(75),
            "achtzig" => Some(80),
            "neunzig" => Some(90),
            "hundert" | "einhundert" => Some(100),
            _ => None,
        }
    } else {
        match low.as_str() {
            "zero" => Some(0),
            "five" => Some(5),
            "ten" => Some(10),
            "fifteen" => Some(15),
            "twenty" => Some(20),
            "thirty" => Some(30),
            "forty" => Some(40),
            "fifty" => Some(50),
            "sixty" => Some(60),
            "seventy" => Some(70),
            "eighty" => Some(80),
            "ninety" => Some(90),
            "hundred" => Some(100),
            _ => None,
        }
    }
}

pub(crate) fn is_common_command_word(folded: &str) -> bool {
    matches!(
        folded,
        "schalte"
            | "mache"
            | "stelle"
            | "bitte"
            | "licht"
            | "lampe"
            | "lampen"
            | "musik"
            | "timer"
            | "wecker"
            | "wetter"
            | "morgen"
            | "heute"
            | "abend"
            | "nacht"
            | "unter"
            | "ueber"
            | "alles"
            | "etwas"
            | "nicht"
            | "wieder"
            | "immer"
            | "spater"
            | "spaeter"
            | "minuten"
            | "stunden"
            | "sekunden"
            | "prozent"
            | "grade"
            | "please"
            | "turn"
            | "switch"
            | "light"
            | "lights"
            | "music"
            | "volume"
            | "weather"
            | "tomorrow"
            | "today"
            | "minutes"
            | "hours"
    )
}
