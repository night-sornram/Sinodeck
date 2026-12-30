use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinyinToken {
    pub raw: String,
    pub display: String,
    /// Mandarin tone 1..=4, or 5 for neutral tone.
    pub tone: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParsedPinyin {
    pub numbered: String,
    pub display: String,
    pub toneless_spaced: String,
    pub toneless_compact: String,
    pub tokens: Vec<PinyinToken>,
}

fn tone_char(vowel: char, tone: u8) -> char {
    match (vowel, tone) {
        ('a', 1) => 'ā',
        ('a', 2) => 'á',
        ('a', 3) => 'ǎ',
        ('a', 4) => 'à',
        ('A', 1) => 'Ā',
        ('A', 2) => 'Á',
        ('A', 3) => 'Ǎ',
        ('A', 4) => 'À',
        ('e', 1) => 'ē',
        ('e', 2) => 'é',
        ('e', 3) => 'ě',
        ('e', 4) => 'è',
        ('E', 1) => 'Ē',
        ('E', 2) => 'É',
        ('E', 3) => 'Ě',
        ('E', 4) => 'È',
        ('i', 1) => 'ī',
        ('i', 2) => 'í',
        ('i', 3) => 'ǐ',
        ('i', 4) => 'ì',
        ('o', 1) => 'ō',
        ('o', 2) => 'ó',
        ('o', 3) => 'ǒ',
        ('o', 4) => 'ò',
        ('O', 1) => 'Ō',
        ('O', 2) => 'Ó',
        ('O', 3) => 'Ǒ',
        ('O', 4) => 'Ò',
        ('u', 1) => 'ū',
        ('u', 2) => 'ú',
        ('u', 3) => 'ǔ',
        ('u', 4) => 'ù',
        ('ü', 1) => 'ǖ',
        ('ü', 2) => 'ǘ',
        ('ü', 3) => 'ǚ',
        ('ü', 4) => 'ǜ',
        _ => vowel,
    }
}

fn is_pinyin_vowel(c: char) -> bool {
    matches!(
        c,
        'a' | 'e' | 'i' | 'o' | 'u' | 'ü' | 'A' | 'E' | 'I' | 'O' | 'U' | 'Ü'
    )
}

/// Converts a single numbered syllable like `zhong1`, `lu:4`, `nv3`, `hao3`, `r5`
/// into a `PinyinToken` with proper diacritic placement.
pub fn convert_numbered_syllable(raw_token: &str) -> PinyinToken {
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return PinyinToken {
            raw: String::new(),
            display: String::new(),
            tone: 5,
        };
    }

    // Check trailing digit 1..=5
    let mut chars: Vec<char> = trimmed.chars().collect();
    let tone = match chars.last().copied() {
        Some(d @ '1'..='5') => {
            chars.pop();
            (d as u8) - b'0'
        }
        _ => 5,
    };

    let base_raw: String = chars.into_iter().collect();
    let normalized = base_raw
        .replace("u:", "ü")
        .replace("U:", "Ü")
        .replace('v', "ü")
        .replace('V', "Ü");

    if !(1..=4).contains(&tone) {
        return PinyinToken {
            raw: trimmed.to_string(),
            display: normalized,
            tone: 5,
        };
    }

    let syl_chars: Vec<char> = normalized.chars().collect();
    let lower: String = normalized.to_lowercase();
    let lower_chars: Vec<char> = lower.chars().collect();

    // Standard Mandarin tone placement rules:
    // 1. 'a' or 'e' always takes the mark
    // 2. 'ou' marks 'o'
    // 3. Otherwise, the final vowel takes the mark (handles 'iu' -> u, 'ui' -> i)
    let mut target_idx: Option<usize> = None;

    for (idx, c) in lower_chars.iter().copied().enumerate() {
        if c == 'a' || c == 'e' {
            target_idx = Some(idx);
            break;
        }
    }

    if target_idx.is_none() {
        for idx in 0..lower_chars.len().saturating_sub(1) {
            if lower_chars[idx] == 'o' && lower_chars[idx + 1] == 'u' {
                target_idx = Some(idx);
                break;
            }
        }
    }

    if target_idx.is_none() {
        for (idx, c) in syl_chars.iter().copied().enumerate().rev() {
            if is_pinyin_vowel(c) {
                target_idx = Some(idx);
                break;
            }
        }
    }

    let mut out = syl_chars;
    if let Some(idx) = target_idx {
        out[idx] = tone_char(out[idx], tone);
    }

    PinyinToken {
        raw: trimmed.to_string(),
        display: out.into_iter().collect(),
        tone,
    }
}

pub fn parse_numbered_pinyin(input: &str) -> ParsedPinyin {
    let tokens: Vec<PinyinToken> = input
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(convert_numbered_syllable)
        .collect();

    let display = tokens
        .iter()
        .map(|t| t.display.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    let toneless_parts: Vec<String> = tokens
        .iter()
        .map(|t| strip_pinyin_tones(&t.display))
        .collect();

    ParsedPinyin {
        numbered: input.trim().to_string(),
        display,
        toneless_spaced: toneless_parts.join(" "),
        toneless_compact: toneless_parts.join(""),
        tokens,
    }
}

/// Strips tone marks and tone digits from any user search query (`zhōngwén`, `zhong1 wen2`, `lǜ`)
/// into lowercase plain ASCII (`zhongwen`, `lv`/`lu`) for flexible FTS5 / prefix lookup.
pub fn strip_pinyin_tones(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            'ā' | 'á' | 'ǎ' | 'à' | 'Ā' | 'Á' | 'Ǎ' | 'À' => out.push('a'),
            'ē' | 'é' | 'ě' | 'è' | 'Ē' | 'É' | 'Ě' | 'È' => out.push('e'),
            'ī' | 'í' | 'ǐ' | 'ì' => out.push('i'),
            'ō' | 'ó' | 'ǒ' | 'ò' | 'Ō' | 'Ó' | 'Ǒ' | 'Ò' => out.push('o'),
            'ū' | 'ú' | 'ǔ' | 'ù' => out.push('u'),
            'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'ü' | 'Ü' => out.push('v'),
            '1'..='5' | '\'' => {}
            other if other.is_ascii_alphanumeric() => out.push(other.to_ascii_lowercase()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_mandarin_tone_placement_accurately() {
        let p = parse_numbered_pinyin("zhong1 guo2 nu:3 hai2 liu2 shui3 gou3");
        assert_eq!(p.display, "zhōng guó nǚ hái liú shuǐ gǒu");
        assert_eq!(p.tokens[0].tone, 1);
        assert_eq!(p.tokens[2].display, "nǚ");
        assert_eq!(p.tokens[2].tone, 3);
        assert_eq!(p.tokens[4].display, "liú");
        assert_eq!(p.tokens[5].display, "shuǐ");
        assert_eq!(p.tokens[6].display, "gǒu");
        assert_eq!(p.toneless_compact, "zhongguonvhailiushuigou");
    }

    #[test]
    fn strips_tones_from_marked_and_numbered_queries() {
        assert_eq!(strip_pinyin_tones("zhōngwén"), "zhongwen");
        assert_eq!(strip_pinyin_tones("zhong1 wen2"), "zhongwen");
        assert_eq!(strip_pinyin_tones("lǜchá"), "lvcha");
    }
}
