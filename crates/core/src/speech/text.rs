//! A reply's markdown as plain sentences, one chunk each, so playback starts after the first and each lights alone.

use crate::collapse_spaces;
use crate::search::strip_passage_links;

/// Sentences shorter than this pack with the next, so a fragment isn't a chunk (and a request) of its own.
const MIN_CHUNK_CHARS: usize = 60;
/// Longest chunk: a longer sentence is cut at a space (a cloud voice takes a few thousand characters a request).
const MAX_CHUNK_CHARS: usize = 600;

/// A reply's markdown as the plain text every engine reads.
pub fn to_speakable_text(markdown: &str) -> String {
    let markdown = strip_passage_links(markdown);
    let mut text = String::with_capacity(markdown.len());
    // One line per block line, so a heading or list item without a full stop never runs into the next sentence.
    let mut in_code = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let spoken = collapse_spaces(&strip_links(&strip_line_markup(line)));
        if !spoken.is_empty() {
            text.push_str(&spoken);
            text.push('\n');
        }
    }
    text.trim_end().to_string()
}

/// Line markers (headings, quotes, list bullets, numbers) and inline markup.
fn strip_line_markup(line: &str) -> String {
    let trimmed = line.trim_start();
    let without_marker = trimmed
        .strip_prefix(|c| c == '#' || c == '>' || c == '-' || c == '*' || c == '+')
        .map(|rest| rest.trim_start_matches('#'))
        .unwrap_or_else(|| strip_list_number(trimmed));
    without_marker
        .chars()
        .filter(|c| !matches!(c, '`' | '*' | '_' | '~' | '|'))
        .collect()
}

fn strip_list_number(line: &str) -> &str {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        &line[digits + 2..]
    } else {
        line
    }
}

/// `[text](url)` → `text`; `![alt](url)` → nothing; `<tag>` → nothing.
fn strip_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(['[', '<', '!']) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if let Some(after) = rest
            .strip_prefix('<')
            .and_then(|r| r.find('>').map(|end| &r[end + 1..]))
        {
            rest = after;
        } else if let Some((label, after)) = split_link(rest.strip_prefix('!').unwrap_or(rest)) {
            if !rest.starts_with('!') {
                out.push_str(label);
            }
            rest = after;
        } else {
            out.push_str(&rest[..1]);
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// `[label](url)rest` → (label, rest).
fn split_link(text: &str) -> Option<(&str, &str)> {
    let body = text.strip_prefix('[')?;
    let label_end = body.find(']')?;
    let after = body[label_end + 1..].strip_prefix('(')?;
    let url_end = after.find(')')?;
    Some((&body[..label_end], &after[url_end + 1..]))
}

/// The text as chunks of one sentence each: short ones packed with the next on their line, long ones cut at a space.
pub fn split_into_sentences(text: &str) -> Vec<String> {
    text.lines().flat_map(split_line).collect()
}

/// One line's sentences as chunks: packing stays inside the line, so a chunk never spans two blocks.
fn split_line(line: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for sentence in split_sentences(line).flat_map(|s| cut_at_spaces(s, MAX_CHUNK_CHARS)) {
        if !current.is_empty() && current.chars().count() + 1 + sentence.chars().count() > MAX_CHUNK_CHARS {
            chunks.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(&sentence);
        if current.chars().count() >= MIN_CHUNK_CHARS {
            chunks.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// A sentence in parts of at most `max` characters, cut between words; a longer word (a web address) is cut itself.
pub fn cut_at_spaces(sentence: &str, max: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let words = sentence.split_whitespace().map(|word| word.chars().collect::<Vec<_>>());
    let words = words.flat_map(|word| word.chunks(max).map(String::from_iter).collect::<Vec<_>>());
    for word in words {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max {
            parts.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(&word);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Where the first finished sentence ends: a mark followed by a space, but not a list's "1. ".
pub(super) fn find_sentence_end(text: &str) -> Option<usize> {
    text.char_indices().find_map(|(at, mark)| {
        let after = at + mark.len_utf8();
        let ends = match mark {
            '.' | '!' | '?' => text[after..].starts_with(' ') && !is_list_number(&text[..at]),
            '。' | '！' | '？' | '।' => true,
            _ => false,
        };
        ends.then_some(after)
    })
}

fn is_list_number(before: &str) -> bool {
    let before = before.trim_start();
    !before.is_empty() && before.chars().all(|c| c.is_ascii_digit())
}

fn split_sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = find_sentence_end(rest).unwrap_or(rest.len());
        let sentence = rest[..end].trim();
        rest = rest[end..].trim_start();
        Some(sentence)
    })
    .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_becomes_plain_speech() {
        let md = "# Title\n\nSee **[the docs](https://x.dev)** now.\n\n```rust\nfn main() {}\n```\n- one\n2. two";
        assert_eq!(to_speakable_text(md), "Title\nSee the docs now.\none\ntwo");
    }

    // T1: a web address is longer than a voice takes at once, and the provider refuses the whole sentence.
    #[test]
    fn no_part_is_longer_than_asked_and_no_letter_is_lost() {
        let address = "x".repeat(450);
        let parts = cut_at_spaces(&format!("See {address} now"), 200);
        assert!(parts.iter().all(|part| part.chars().count() <= 200), "{parts:?}");
        assert_eq!(parts.concat().replace(' ', ""), format!("See{address}now"));
    }

    // T2: sentences run together in one chunk, a fragment is a chunk of its own, or a long one passes a request's size.
    #[test]
    fn each_sentence_is_a_chunk_fragments_pack_and_long_ones_cut_at_a_space() {
        let first = "This is the first sentence, long enough to stand on its own.";
        let text = format!("{first} Short. And this one follows the short one closely here.");
        let chunks = split_into_sentences(&text);
        assert_eq!(chunks[0], first);
        assert!(chunks[1].starts_with("Short. And"));
        let long = "word ".repeat(200);
        assert!(
            split_into_sentences(&long)
                .iter()
                .all(|c| c.chars().count() <= MAX_CHUNK_CHARS)
        );
    }
}
