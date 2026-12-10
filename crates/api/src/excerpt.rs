//! A passage as one short plain line: its Markdown read as words (`to_speakable_text`) without its headings, cut at a
//! word.

/// A notice's body: about what macOS shows on a notification's first line.
pub(crate) const NOTICE_CHARS: usize = 40;
/// A source's line under its title in a reply's sources menu.
pub(crate) const SOURCE_CHARS: usize = 90;

/// `text`'s first words as plain text on one line, at most `chars` long with the ellipsis.
pub(crate) fn make_excerpt(text: &str, chars: usize) -> String {
    let body: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    let line = roci_core::speech::text::to_speakable_text(&body.join("\n")).replace('\n', " ");
    if line.chars().count() <= chars {
        return line;
    }
    let cut: String = line.chars().take(chars).collect();
    let whole_words = cut.rsplit_once(' ').map_or(cut.as_str(), |(words, _)| words);
    format!("{}…", whole_words.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_excerpt_is_one_plain_line_cut_at_a_word() {
        assert_eq!(make_excerpt("a  b\nc", NOTICE_CHARS), "a b c");
        assert_eq!(
            make_excerpt(
                "**FFI (Foreign Function Interface)** is a mechanism that lets code call",
                NOTICE_CHARS
            ),
            "FFI (Foreign Function Interface) is a…"
        );
        assert_eq!(
            make_excerpt("### Summary\nThe team met.", SOURCE_CHARS),
            "The team met."
        );
    }
}
