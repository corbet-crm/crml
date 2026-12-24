// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! Names as headers write them: quoted, encoded, spelled in several ways.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use encoding_rs::Encoding;
use std::collections::BTreeMap;

const RECENT: i64 = 2 * 365 * 86_400;

/// Longer names are cut before they are decoded.
const LONGEST: usize = 500;

/// Direction marks, zero-width characters and tags: they show nothing and can hide text from a reader.
/// The joiners (U+200C, U+200D) stay, scripts need them.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{61c}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// The readable name, or `None` when there is none (empty, or only an address).
pub fn clean(raw: &str) -> Option<String> {
    let raw: String = raw.trim().chars().take(LONGEST).collect();
    let mut text = decode_words(&raw);
    text.retain(|c| !is_invisible(c));
    for quote in ['"', '\''] {
        if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
            text = text[1..text.len() - 1].to_owned();
        }
    }
    let text = text.replace("\\\"", "\"").replace("\\\\", "\\");
    let text = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty() && !text.contains('@')).then_some(text)
}

/// RFC 2047 encoded words; what cannot be read stays as it is. Neighbouring words of one character set are
/// joined before they are decoded: one character may be split between them.
fn decode_words(text: &str) -> String {
    let mut out = String::new();
    let mut pending: Option<(&'static Encoding, Vec<u8>)> = None;
    let flush = |pending: &mut Option<(&'static Encoding, Vec<u8>)>, out: &mut String| {
        if let Some((encoding, bytes)) = pending.take() {
            out.push_str(&encoding.decode(&bytes).0);
        }
    };
    let mut rest = text;
    while let Some(start) = rest.find("=?") {
        let (before, word) = rest.split_at(start);
        match decode_word(word) {
            Some((encoding, bytes, length)) => {
                // white space between two encoded words is not part of the text
                match &mut pending {
                    Some((last, joined)) if before.trim().is_empty() && *last == encoding => {
                        joined.extend(bytes);
                    }
                    other => {
                        let neighbour = other.is_some() && before.trim().is_empty();
                        flush(other, &mut out);
                        if !neighbour {
                            out.push_str(before);
                        }
                        *other = Some((encoding, bytes));
                    }
                }
                rest = &word[length..];
            }
            None => {
                flush(&mut pending, &mut out);
                out.push_str(before);
                out.push_str("=?");
                rest = &word[2..];
            }
        }
    }
    flush(&mut pending, &mut out);
    out.push_str(rest);
    out
}

/// One `=?charset?B|Q?text?=` at the start of `word`: its character set, its bytes and how much it took.
fn decode_word(word: &str) -> Option<(&'static Encoding, Vec<u8>, usize)> {
    let body = word.strip_prefix("=?")?;
    let (charset, body) = body.split_once('?')?;
    let (how, body) = body.split_once('?')?;
    let end = body.find("?=")?;
    let data = &body[..end];
    let charset = charset.split('*').next()?;
    let bytes = match how {
        "B" | "b" => STANDARD_NO_PAD.decode(data.trim_end_matches('=')).ok()?,
        "Q" | "q" => quoted(data),
        _ => return None,
    };
    let encoding = Encoding::for_label(charset.as_bytes())?;
    let length = word.len() - body.len() + end + 2;
    Some((encoding, bytes, length))
}

fn quoted(data: &str) -> Vec<u8> {
    let b = data.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |at: usize| b.get(at).and_then(|&c| (c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'=', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
            (b'_', ..) => out.push(b' '),
            (c, ..) => out.push(c),
        }
        i += 1;
    }
    out
}

/// The spelling that wins: the most frequent of the last two years, then the longest (then the first in order).
pub fn preferred<'a>(
    seen: impl IntoIterator<Item = (&'a str, Option<i64>)>,
    now: i64,
) -> Option<String> {
    let mut recent: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, when) in seen {
        let count = recent.entry(name).or_default();
        *count += usize::from(when.is_some_and(|w| w >= now - RECENT));
    }
    recent
        .into_iter()
        .rev()
        .max_by_key(|(name, count)| (*count, name.chars().count()))
        .map(|(name, _)| name.to_owned())
}

/// The form two names are compared in: `Doe, Jane` and `jane  doe` are equal. `None` for a single word.
pub fn full_name_key(name: &str) -> Option<String> {
    let name = match name.split_once(',') {
        Some((last, first)) if !first.contains(',') => format!("{first} {last}"),
        _ => name.to_owned(),
    };
    let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    (words.len() > 1).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_and_encoded_names_are_decoded() {
        assert_eq!(clean("\"Jane Doe\"").as_deref(), Some("Jane Doe"));
        assert_eq!(
            clean("=?utf-8?Q?J=C3=B6rg_M=C3=BCller?=").as_deref(),
            Some("Jörg Müller")
        );
        assert_eq!(
            clean("=?UTF-8?B?SsO2cmc=?= =?iso-8859-1?Q?_M=FCller?=").as_deref(),
            Some("Jörg Müller")
        );
        assert_eq!(clean("'jane@example.org'"), None);
        assert_eq!(clean("=?nope?Q?x?="), Some("=?nope?Q?x?=".into()));
        assert_eq!(clean("=?"), Some("=?".into()));
    }

    #[test]
    fn a_character_split_between_two_words_stays_whole() {
        // the two bytes of one letter, one in each word
        assert_eq!(
            clean("=?utf-8?Q?J=C3?= =?UTF-8?Q?=B6rg?=").as_deref(),
            Some("Jörg")
        );
        assert_eq!(
            clean("=?utf-8?B?SsM=?=\r\n =?utf-8?B?tnJn?=").as_deref(),
            Some("Jörg")
        );
        assert_eq!(
            clean("=?utf-8?Q?J=C3=B6rg?= X =?utf-8?Q?K?=").as_deref(),
            Some("Jörg X K")
        );
    }

    #[test]
    fn the_recent_frequent_spelling_wins_then_the_longest() {
        let now = 1_000_000_000;
        let old = Some(now - 3 * 365 * 86_400);
        let new = Some(now - 1000);
        assert_eq!(
            preferred([("J. Doe", new), ("Jane Doe", old), ("Jane Doe", old)], now).as_deref(),
            Some("J. Doe")
        );
        assert_eq!(
            preferred([("J. Doe", old), ("Jane Doe", old)], now).as_deref(),
            Some("Jane Doe")
        );
    }
}
