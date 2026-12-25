//! Links from an answer to the passages it draws on: ordinary Markdown links the model copies, `[p. 12](passage:3fa1c2)`.

use sha2::{Digest, Sha256};

use super::pieces::split_after;

/// Between a passage link's label and its key.
const TARGET_OPEN: &str = "](passage:";
/// Longest label a passage link has; text after a `[` longer than this is no link.
const MAX_LABEL_CHARS: usize = 120;
/// What ends a sentence.
const SENTENCE_ENDS: &[char] = &['.', '!', '?'];
/// Bytes of the hash a key keeps: enough to tell a chat's passages apart, short enough to copy without a slip.
const KEY_BYTES: usize = 3;

/// A passage's key, made from what it is, so the same passage has it in every search and every chat.
pub fn make_passage_key(path: &str, page: Option<i32>, words: Option<&str>) -> String {
    let mut hasher = Sha256::new();
    for field in [path, &page.unwrap_or_default().to_string(), words.unwrap_or_default()] {
        hasher.update(field.as_bytes());
        hasher.update([0]);
    }
    let hash = hasher.finalize();
    hash.iter().take(KEY_BYTES).map(|b| format!("{b:02x}")).collect()
}

/// The link to the passage `key`, labelled with its page, or its document's `name` where there are none.
pub fn make_passage_link(name: &str, page: Option<i32>, key: &str) -> String {
    let label = page.map_or_else(|| name.replace(['[', ']', '\n'], " "), |page| format!("p. {page}"));
    format!("[{label}{TARGET_OPEN}{key})")
}

/// `markdown` with only the passage links whose key `keeps`; one that goes takes the spaces before it along.
pub fn retain_passage_links(markdown: &str, keeps: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(at) = rest.find(TARGET_OPEN) {
        let target = &rest[at + TARGET_OPEN.len()..];
        let (Some(open), Some(close)) = (rest[..at].rfind('['), target.find(')')) else {
            out.push_str(&rest[..at + TARGET_OPEN.len()]);
            rest = target;
            continue;
        };
        let after = &target[close + 1..];
        if keeps(&target[..close]) {
            out.push_str(&rest[..rest.len() - after.len()]);
        } else {
            out.push_str(rest[..open].trim_end_matches(' '));
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `markdown` without its passage links: what leaves the chat, where they open nothing.
pub fn strip_passage_links(markdown: &str) -> String {
    retain_passage_links(markdown, |_| false)
}

/// The sentence each link to passage `key` in `markdown` follows.
pub fn list_linked_sentences(markdown: &str, key: &str) -> Vec<String> {
    let target = format!("{TARGET_OPEN}{key})");
    let found = markdown.match_indices(&target).filter_map(|(at, _)| {
        let before = &markdown[..markdown[..at].rfind('[')?];
        let start = before.rfind(['\n', ')']).map_or(0, |end| end + 1);
        split_after(before[start..].trim(), SENTENCE_ENDS).pop()
    });
    found.filter(|sentence| !sentence.is_empty()).collect()
}

/// Where a passage link may still be arriving at the end of `text`; its length when none is.
pub fn find_open_link(text: &str) -> usize {
    let open = text.rfind('[').filter(|&at| is_link_start(&text[at + 1..]));
    open.map_or(text.len(), |at| text[..at].trim_end_matches(' ').len())
}

/// Whether what follows a `[` could go on to be a passage link.
fn is_link_start(text: &str) -> bool {
    if text.contains('\n') {
        return false;
    }
    let Some(end) = text.find(']') else {
        return text.chars().count() <= MAX_LABEL_CHARS;
    };
    match text[end..].strip_prefix(TARGET_OPEN) {
        Some(key) => key.len() <= MAX_LABEL_CHARS && !key.contains(')'),
        None => TARGET_OPEN.starts_with(&text[end..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_leave_text_as_it_would_read_without_them() {
        let text = "Swaps are quick. It takes 12 minutes. [p. 12](passage:aa) [p. 3](passage:bb.3)\nSee [the site](https://a.com).";
        assert_eq!(
            strip_passage_links(text),
            "Swaps are quick. It takes 12 minutes.\nSee [the site](https://a.com)."
        );
        assert_eq!(
            retain_passage_links(text, |key| key == "aa"),
            "Swaps are quick. It takes 12 minutes. [p. 12](passage:aa)\nSee [the site](https://a.com)."
        );
        assert_eq!(list_linked_sentences(text, "aa"), ["It takes 12 minutes."]);
    }
}
