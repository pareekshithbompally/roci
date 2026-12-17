//! Markdown as the HTML Apple Notes takes: pulldown-cmark writes it; this only changes what Notes would lose. Notes drops
//! the space between blocks (a blank line stands in), line breaks, a code block's indentation and quotes' style, and has
//! no checkboxes.

use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};

const BLANK_LINE: &str = "<div><br></div>\n";

/// A note titled `title` with `markdown` under it. The title is the note's first line, which Notes names it by, so a
/// heading that repeats it at the top is left out.
pub fn render_note(title: &str, markdown: &str) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut blocks = Blocks::default();
    let heading = Tag::Heading {
        level: HeadingLevel::H1,
        id: None,
        classes: Vec::new(),
        attrs: Vec::new(),
    };
    for event in [
        Event::Start(heading),
        Event::Text(title.trim().into()),
        Event::End(TagEnd::Heading(HeadingLevel::H1)),
    ] {
        blocks.add(event);
    }
    for event in Parser::new_ext(strip_title(title, markdown), options) {
        blocks.add(event);
    }
    let mut body = String::new();
    html::push_html(&mut body, blocks.events.into_iter());
    body
}

/// `markdown` without a first line that is only a heading saying `title`.
fn strip_title<'a>(title: &str, markdown: &'a str) -> &'a str {
    let markdown = markdown.trim_start();
    let (first, rest) = markdown.split_once('\n').unwrap_or((markdown, ""));
    match first.strip_prefix('#') {
        Some(heading) if heading.trim_matches(['#', ' ', '\r']) == title.trim() => rest,
        _ => markdown,
    }
}

/// The events for the HTML writer, with Notes' gaps filled in.
#[derive(Default)]
struct Blocks<'a> {
    events: Vec<Event<'a>>,
    /// How many blocks the next event is inside.
    depth: usize,
    list_depth: usize,
    in_code: bool,
    in_paragraph: bool,
    /// The last block was a heading, which sits on what it heads.
    after_heading: bool,
}

impl<'a> Blocks<'a> {
    fn add(&mut self, event: Event<'a>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) if self.in_code => self.add_code(&text),
            // A note shows HTML as its words: "<Friday>" in a transcript is something said.
            Event::Html(text) | Event::InlineHtml(text) => self.events.push(Event::Text(text)),
            // Each line of a paragraph is its own.
            Event::HardBreak if self.in_paragraph => self.push_html("</p>\n<p>"),
            Event::HardBreak => self.events.push(Event::SoftBreak),
            Event::TaskListMarker(done) => self.events.push(Event::Text(if done { "☑ " } else { "☐ " }.into())),
            other => self.events.push(other),
        }
    }

    fn start(&mut self, tag: Tag<'a>) {
        let is_inline = matches!(
            tag,
            Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
        );
        if !is_inline {
            if self.depth == 0 && !self.events.is_empty() && !self.after_heading {
                self.push_html(BLANK_LINE);
            }
            self.depth += 1;
        }
        match tag {
            Tag::CodeBlock(_) => self.in_code = true,
            Tag::BlockQuote(_) => {}
            // A picture's address means nothing in Notes: its words stay.
            Tag::Image { .. } => {}
            Tag::HtmlBlock => self.events.push(Event::Start(Tag::Paragraph)),
            // A spaced list's items are lines, as a tight list's are.
            Tag::Paragraph if self.list_depth > 0 => {}
            Tag::Paragraph => {
                self.in_paragraph = true;
                self.events.push(Event::Start(Tag::Paragraph));
            }
            Tag::List(start) => {
                self.list_depth += 1;
                self.events.push(Event::Start(Tag::List(start)));
            }
            tag => self.events.push(Event::Start(tag)),
        }
    }

    fn end(&mut self, tag: TagEnd) {
        if !matches!(
            tag,
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image
        ) {
            self.depth -= 1;
            self.after_heading = matches!(tag, TagEnd::Heading(_));
        }
        match tag {
            TagEnd::CodeBlock => self.in_code = false,
            TagEnd::BlockQuote(_) | TagEnd::Image => {}
            TagEnd::HtmlBlock => self.events.push(Event::End(TagEnd::Paragraph)),
            TagEnd::Paragraph if self.list_depth > 0 => {}
            TagEnd::Paragraph => {
                self.in_paragraph = false;
                self.events.push(Event::End(TagEnd::Paragraph));
            }
            TagEnd::List(ordered) => {
                self.list_depth -= 1;
                self.events.push(Event::End(TagEnd::List(ordered)));
            }
            tag => self.events.push(Event::End(tag)),
        }
    }

    /// A code block's lines, each its own monospaced line with its indentation kept.
    fn add_code(&mut self, text: &str) {
        for line in text.lines() {
            let code = line.trim_start();
            let indent = line.chars().count() - code.chars().count();
            self.push_html("<div><tt>");
            self.events
                .push(Event::Text(CowStr::from("\u{a0}".repeat(indent) + code)));
            self.push_html(if line.is_empty() {
                "<br></tt></div>\n"
            } else {
                "</tt></div>\n"
            });
        }
    }

    fn push_html(&mut self, text: &'static str) {
        self.events.push(Event::Html(text.into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_has_its_title_once_and_space_between_its_blocks() {
        let html = render_note(
            "Plans & prices",
            "# Plans & prices\n\nOne **bold** <Friday>\n\n## Next\n\n- a\n\n- b\n  - c\n\n1. first\n\nEnd",
        );
        assert_eq!(
            html,
            "<h1>Plans &amp; prices</h1>\n\
             <p>One <strong>bold</strong> &lt;Friday&gt;</p>\n\
             <div><br></div>\n<h2>Next</h2>\n\
             <ul>\n<li>a</li>\n<li>b\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n\
             <div><br></div>\n<ol>\n<li>first</li>\n</ol>\n\
             <div><br></div>\n<p>End</p>\n"
        );
    }

    #[test]
    fn code_keeps_its_indentation_and_tasks_show_their_state() {
        let html = render_note("T", "```rust\nfn a() {\n  b < c\n}\n```\n\n- [ ] open\n- [x] done");
        assert!(html.contains("<div><tt>\u{a0}\u{a0}b &lt; c</tt></div>"), "{html}");
        assert!(html.contains("☐ open") && html.contains("☑ done"), "{html}");
    }
}
