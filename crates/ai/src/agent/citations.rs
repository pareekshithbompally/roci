//! Citations in the answer as it streams: GPT's private-use web markers become source links or go, and a link to a
//! passage stays only when a tool gave the model that passage.

use std::collections::HashSet;

use roci_core::search::{find_open_link, retain_passage_links};

use crate::tools::DocumentCitation;

/// GPT's private-use citation marker: open, kind, separator, field(s), close.
const MARKER_OPEN: char = '\u{e200}';
const MARKER_CLOSE: char = '\u{e201}';
const MARKER_SEPARATOR: char = '\u{e202}';

/// The title a source link carries, so the chat draws it as a source pill.
pub const SOURCE_LINK_TITLE: &str = "source";

/// A `link` marker becomes a source pill; any other is dropped.
fn marker_text(kind: &str, fields: &str) -> String {
    if kind != "link" {
        return String::new();
    }
    let first = fields.split(MARKER_SEPARATOR).next().unwrap_or_default();
    match reqwest::Url::parse(first) {
        Ok(url) => {
            let host = url.host_str().unwrap_or_default();
            let site = host.strip_prefix("www.").unwrap_or(host);
            format!("[{site}](<{}> \"{SOURCE_LINK_TITLE}\")", url.as_str())
        }
        Err(_) => String::new(),
    }
}

/// Every complete marker replaced by its text.
fn replace_markers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find(MARKER_OPEN) {
        out.push_str(&rest[..open]);
        let after = &rest[open + MARKER_OPEN.len_utf8()..];
        match parse_marker(after) {
            Some((kind, fields, used)) => {
                out.push_str(&marker_text(kind, fields));
                rest = &after[used..];
            }
            None => {
                out.push(MARKER_OPEN);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `kind \u{e202} fields \u{e201}` at the start of `text`: the kind, the fields and how many bytes the marker took.
fn parse_marker(text: &str) -> Option<(&str, &str, usize)> {
    let kind_len = text.find(|c: char| !(c.is_ascii_lowercase() || c == '_'))?;
    if kind_len == 0 || !text[kind_len..].starts_with(MARKER_SEPARATOR) {
        return None;
    }
    let fields_start = kind_len + MARKER_SEPARATOR.len_utf8();
    let fields_len = text[fields_start..].find([MARKER_OPEN, MARKER_CLOSE])?;
    let close = fields_start + fields_len;
    if !text[close..].starts_with(MARKER_CLOSE) {
        return None;
    }
    Some((
        &text[..kind_len],
        &text[fields_start..close],
        close + MARKER_CLOSE.len_utf8(),
    ))
}

/// Where `text` stops being safe to clean: an unclosed marker is held back until its close arrives.
fn find_open_marker(text: &str) -> usize {
    match text.rfind(MARKER_OPEN) {
        Some(open) if !text[open..].contains(MARKER_CLOSE) => open,
        _ => text.len(),
    }
}

/// The answer's text as it streams, its citations made links or gone.
#[derive(Debug, Default)]
pub struct CitationFilter {
    held: String,
    /// The passages the model was given, by key.
    given: HashSet<String>,
}

impl CitationFilter {
    /// Lets the answer link to `citations`.
    pub fn allow_passages<'a>(&mut self, citations: impl IntoIterator<Item = &'a DocumentCitation>) {
        self.given.extend(citations.into_iter().map(DocumentCitation::make_key));
    }

    fn clean(&self, text: &str) -> String {
        retain_passage_links(&replace_markers(text), |key| self.given.contains(split_key(key).0))
    }

    /// The clean text of one delta (possibly empty while a marker is open).
    pub fn filter_delta(&mut self, delta: &str) -> String {
        let text = std::mem::take(&mut self.held) + delta;
        let cut = find_open_marker(&text).min(find_open_link(&text));
        self.held = text[cut..].to_owned();
        self.clean(&text[..cut])
    }

    /// What was held when the text ends, cleaned.
    pub fn finish_text(&mut self) -> String {
        let held = std::mem::take(&mut self.held);
        self.clean(&held)
    }
}

/// A link's key as (the citation's own, the page added to it): `3fa1c2.7` is page 7 of a document read whole.
pub fn split_key(key: &str) -> (&str, Option<i32>) {
    match key.split_once('.') {
        Some((own, page)) => (own, page.parse().ok()),
        None => (key, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_stays_only_to_a_passage_the_model_was_given() {
        let citation = DocumentCitation {
            path: "assets/h.pdf".into(),
            name: "Handbook".into(),
            page: Some(12),
            excerpt: String::new(),
            passage: Some("A swap takes 12 minutes.".into()),
            score: 1.0,
        };
        let mut filter = CitationFilter::default();
        filter.allow_passages([&citation]);
        let link = citation.make_link();
        let (start, end) = link.split_at(9);
        assert_eq!(filter.filter_delta(&format!("It takes 12. {start}")), "It takes 12.");
        assert_eq!(
            filter.filter_delta(&format!("{end} Two people [p. 9](passage:made0up). x[0")),
            format!(" {link} Two people. x")
        );
        assert_eq!(filter.finish_text(), "[0");
    }

    #[test]
    fn code_and_html_come_through_whole() {
        let text = "Use `nums[0]` or [1]:\n```html\n<cite>Dune</cite>\n```";
        let mut filter = CitationFilter::default();
        assert_eq!(filter.filter_delta(text) + &filter.finish_text(), text);
        let (start, end) = text.split_at(10);
        let split = filter.filter_delta(start) + &filter.filter_delta(end) + &filter.finish_text();
        assert_eq!(split, text);
    }

    #[test]
    fn a_link_marker_becomes_a_source_pill_and_any_other_goes() {
        let text = "Rates rose.\u{e200}cite\u{e202}turn0search1\u{e201} More at \u{e200}link\u{e202}https://www.example.com\u{e202}x\u{e201}";
        assert_eq!(
            replace_markers(text),
            "Rates rose. More at [example.com](<https://www.example.com/> \"source\")"
        );
    }

    #[test]
    fn a_marker_split_across_chunks_is_held_until_it_closes() {
        let mut filter = CitationFilter::default();
        assert_eq!(filter.filter_delta("Rates rose.\u{e200}cite\u{e202}tur"), "Rates rose.");
        assert_eq!(filter.filter_delta("n0\u{e201} Then"), " Then");
        assert_eq!(filter.filter_delta(" more\u{e200}cite"), " more");
        assert_eq!(filter.finish_text(), "\u{e200}cite");
    }
}
