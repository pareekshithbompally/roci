//! Web search citations in the answer: GPT's private-use citation markers (`\u{e200}kind\u{e202}fields\u{e201}`) become
//! source links (a `link` marker) or go (any other), and `[n]` and `<cite>` tags are removed. Used only while web search is
//! on, so code like `arr[0]` survives otherwise. The answer is cleaned everywhere it goes: the screen, the saved chat, the
//! next step's input.

/// GPT's private-use citation marker: open, kind, separator, field(s), close.
const MARKER_OPEN: char = '\u{e200}';
const MARKER_CLOSE: char = '\u{e201}';
const MARKER_SEPARATOR: char = '\u{e202}';

/// The title a source link carries, so the chat draws it as a source pill.
pub const SOURCE_LINK_TITLE: &str = "source";

/// A `link` marker becomes a source pill (a markdown link titled `SOURCE_LINK_TITLE`, named by its site); any other is
/// dropped.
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

/// `kind \u{e202} fields \u{e201}` at the start of `text` (just past an open): the kind (`[a-z_]+`), the fields (no open or
/// close in them) and how many bytes the marker took.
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

/// `<cite …>` and `</cite>` tags left out (their words stay).
fn remove_cite_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tag = &rest[at..];
        let name = tag
            .strip_prefix("</")
            .or_else(|| tag.strip_prefix('<'))
            .unwrap_or_default();
        if name.starts_with("cite")
            && let Some(end) = tag.find('>')
        {
            rest = &tag[end + 1..];
            continue;
        }
        out.push('<');
        rest = &tag[1..];
    }
    out.push_str(rest);
    out
}

/// `[n]` left out, unless it is a markdown link's text (`[1](https://…)`).
fn remove_numbered_refs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        let closes = digits > 0 && after[digits..].starts_with(']');
        if closes && !after[digits + 1..].starts_with('(') {
            rest = &after[digits + 1..];
            continue;
        }
        out.push('[');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Drops provider citation markers (a link marker becomes a source pill); used only while web search is on.
pub fn strip_web_citations(text: &str) -> String {
    remove_numbered_refs(&remove_cite_tags(&replace_markers(text)))
}

/// Where `text` stops being safe to clean: an unclosed marker is held back until its close arrives.
fn find_held_from(text: &str) -> usize {
    match text.rfind(MARKER_OPEN) {
        Some(open) if !text[open..].contains(MARKER_CLOSE) => open,
        _ => text.len(),
    }
}

/// The answer's text as it streams, without citation markers. A marker split across chunks is held until it closes, or
/// the text ends.
#[derive(Debug, Default)]
pub struct CitationFilter {
    held: String,
}

impl CitationFilter {
    /// The clean text of one delta (possibly empty while a marker is open).
    pub fn filter_delta(&mut self, delta: &str) -> String {
        let text = std::mem::take(&mut self.held) + delta;
        let cut = find_held_from(&text);
        self.held = text[cut..].to_owned();
        strip_web_citations(&text[..cut])
    }

    /// What was held when the text ends, cleaned.
    pub fn finish_text(&mut self) -> String {
        let held = std::mem::take(&mut self.held);
        if held.is_empty() {
            return held;
        }
        strip_web_citations(&held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_numbered_markers_and_cite_tags() {
        assert_eq!(strip_web_citations("Paris is the capital[1]."), "Paris is the capital.");
        assert_eq!(strip_web_citations("<cite index=\"1\">Paris</cite>"), "Paris");
    }

    #[test]
    fn keeps_markdown_links() {
        assert_eq!(
            strip_web_citations("see [1](https://example.com)"),
            "see [1](https://example.com)"
        );
    }

    #[test]
    fn a_link_marker_becomes_a_source_pill_and_any_other_goes() {
        let text = "Rates rose.\u{e200}cite\u{e202}turn0search1\u{e201} More at \u{e200}link\u{e202}https://www.example.com\u{e202}x\u{e201}";
        assert_eq!(
            strip_web_citations(text),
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
