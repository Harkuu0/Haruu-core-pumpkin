use std::{
    collections::HashMap,
    sync::{
        OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Vi,
    En,
}

impl Default for Language {
    fn default() -> Self {
        Self::Vi
    }
}

impl Language {
    fn from_u8(value: u8) -> Self {
        if value == 1 { Self::En } else { Self::Vi }
    }

    fn as_u8(self) -> u8 {
        match self {
            Self::Vi => 0,
            Self::En => 1,
        }
    }
}

static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    CURRENT_LANGUAGE.store(language.as_u8(), Ordering::Relaxed);
}

#[must_use]
pub fn language() -> Language {
    Language::from_u8(CURRENT_LANGUAGE.load(Ordering::Relaxed))
}

enum Segment {
    Literal(String),
    Placeholder,
}

struct Pattern {
    parts: Vec<Segment>,
    translation: Vec<Segment>,
    literal_len: usize,
}

struct Catalog {
    exact: HashMap<String, String>,
    patterns: Vec<Pattern>,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

fn catalog() -> &'static Catalog {
    CATALOG.get_or_init(|| {
        let raw: HashMap<String, String> =
            serde_json::from_str(include_str!("../locales/en.json")).unwrap_or_default();
        let mut patterns = Vec::new();
        for (source, translation) in &raw {
            if source.contains('{') {
                let parts = parse_segments(source);
                let translation = parse_segments(translation);
                let literal_len = parts
                    .iter()
                    .map(|segment| match segment {
                        Segment::Literal(text) => text.len(),
                        Segment::Placeholder => 0,
                    })
                    .sum();
                patterns.push(Pattern {
                    parts,
                    translation,
                    literal_len,
                });
            }
        }
        patterns.sort_by(|a, b| b.literal_len.cmp(&a.literal_len));
        Catalog {
            exact: raw,
            patterns,
        }
    })
}

fn parse_segments(input: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        let Some(close_rel) = rest[open + 1..].find('}') else {
            break;
        };
        let close = open + 1 + close_rel;
        if open > 0 {
            segments.push(Segment::Literal(rest[..open].to_string()));
        }
        segments.push(Segment::Placeholder);
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        segments.push(Segment::Literal(rest.to_string()));
    }
    segments
}

fn match_pattern(parts: &[Segment], input: &str) -> Option<Vec<String>> {
    let mut captures = Vec::new();
    let mut rest = input;
    for (index, segment) in parts.iter().enumerate() {
        match segment {
            Segment::Literal(literal) => {
                if !rest.starts_with(literal.as_str()) {
                    return None;
                }
                rest = &rest[literal.len()..];
            }
            Segment::Placeholder => {
                let next_literal = parts[index + 1..].iter().find_map(|next| match next {
                    Segment::Literal(literal) if !literal.is_empty() => Some(literal.as_str()),
                    _ => None,
                });
                if let Some(literal) = next_literal {
                    let position = rest.find(literal)?;
                    captures.push(rest[..position].to_string());
                    rest = &rest[position..];
                } else {
                    captures.push(rest.to_string());
                    rest = "";
                }
            }
        }
    }
    if rest.is_empty() {
        Some(captures)
    } else {
        None
    }
}

fn render_segments(segments: &[Segment], captures: &[String], out: &mut String) {
    let mut capture_index = 0;
    for segment in segments {
        match segment {
            Segment::Literal(text) => out.push_str(text),
            Segment::Placeholder => {
                if let Some(value) = captures.get(capture_index) {
                    let translated = translate_to_en(value);
                    out.push_str(&translated);
                }
                capture_index += 1;
            }
        }
    }
}

fn has_color_prefix(input: &str) -> bool {
    let bytes = input.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'&' {
        return false;
    }
    let code = bytes[1].to_ascii_lowercase();
    matches!(code, b'0'..=b'9' | b'a'..=b'f' | b'k'..=b'o' | b'r')
}

fn translate_to_en(input: &str) -> String {
    let catalog = catalog();
    if let Some(translation) = catalog.exact.get(input) {
        return translation.clone();
    }
    for pattern in &catalog.patterns {
        if let Some(captures) = match_pattern(&pattern.parts, input) {
            let mut out = String::with_capacity(input.len() + 16);
            render_segments(&pattern.translation, &captures, &mut out);
            return out;
        }
    }
    if has_color_prefix(input) {
        let (prefix, rest) = input.split_at(2);
        let translated_rest = translate_to_en(rest);
        if translated_rest != rest {
            let mut out = String::with_capacity(prefix.len() + translated_rest.len());
            out.push_str(prefix);
            out.push_str(&translated_rest);
            return out;
        }
    }
    input.to_string()
}

#[must_use]
pub fn translate(input: &str) -> String {
    if language() == Language::Vi {
        input.to_string()
    } else {
        translate_to_en(input)
    }
}
