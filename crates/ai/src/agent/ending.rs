//! Takes the block a reply ends with (`prompts::chat_ending`) out of the answer as it streams, and reads the chat's name
//! and the follow-ups from it. Models are loose with the block's shape, so any of it may be missing: a reply without one
//! just has no follow-ups.

use crate::prompts::chat_ending::{ENDING_CLOSE, ENDING_OPEN, SUGGESTION_COUNT, TITLE_LABEL};

/// What a reply's ending gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ending {
    pub title: Option<String>,
    pub suggestions: Vec<String>,
}

/// Splits a streamed answer from its ending.
#[derive(Debug, Default)]
pub struct EndingFilter {
    /// Text that may be the start of the block: kept back until more comes.
    held: String,
    /// The block so far, once it has opened.
    block: Option<String>,
}

impl EndingFilter {
    /// The part of `delta` (and of what was held back) that is answer.
    pub fn filter_delta(&mut self, delta: &str) -> String {
        if let Some(block) = &mut self.block {
            block.push_str(delta);
            return String::new();
        }
        self.held.push_str(delta);
        if let Some(at) = self.held.find(ENDING_OPEN) {
            self.block = Some(self.held.split_off(at + ENDING_OPEN.len()));
            let answer = self.held[..at].trim_end().to_owned();
            self.held.clear();
            return answer;
        }
        let keep = self.held.split_off(find_possible_open(&self.held));
        std::mem::replace(&mut self.held, keep)
    }

    /// The run of text is over: what was held back is answer after all.
    pub fn finish_text(&mut self) -> String {
        std::mem::take(&mut self.held)
    }

    /// A tool call follows, so a block before it ended nothing.
    pub fn reset(&mut self) {
        self.block = None;
    }

    /// What the block holds.
    pub fn read(&mut self) -> Ending {
        self.block.take().map(|block| read_block(&block)).unwrap_or_default()
    }
}

/// Where in `text` the block may be starting: a first part of its opening tag at the very end, or the line breaks before
/// one; the text's end when it can't be.
fn find_possible_open(text: &str) -> usize {
    let tag = (1..ENDING_OPEN.len())
        .rev()
        .find(|&length| text.ends_with(&ENDING_OPEN[..length]))
        .map_or(text.len(), |length| text.len() - length);
    let words = text[..tag].trim_end().len();
    if text[words..tag].contains('\n') { words } else { tag }
}

/// The block's lines: the one labelled as the title, or a first plain line above a list; the rest are follow-ups.
fn read_block(block: &str) -> Ending {
    let inside = block.split(ENDING_CLOSE).next().unwrap_or_default();
    let lines: Vec<&str> = inside.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let has_list = lines.iter().any(|line| strip_marker(line).is_some());
    let mut ending = Ending::default();
    for (index, line) in lines.into_iter().enumerate() {
        let item = strip_marker(line);
        if let Some(title) = strip_label(item.unwrap_or(line)) {
            ending.title = tidy_title(title);
        } else if item.is_none() && has_list {
            if index == 0 {
                ending.title = tidy_title(line);
            }
        } else {
            let text = strip_quotes(item.unwrap_or(line));
            if !text.is_empty() && !text.starts_with('<') && ending.suggestions.len() < SUGGESTION_COUNT {
                ending.suggestions.push(text.to_owned());
            }
        }
    }
    ending
}

/// A list line without its marker ("- ", "* ", "• ", "1. ", "1) "); None for a plain line.
fn strip_marker(line: &str) -> Option<&str> {
    if let Some(rest) = ["- ", "* ", "• "].iter().find_map(|marker| line.strip_prefix(marker)) {
        return Some(rest.trim());
    }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == line.len() {
        return None;
    }
    rest.strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))
        .map(str::trim)
}

fn strip_label(line: &str) -> Option<&str> {
    let label = line.get(..TITLE_LABEL.len())?;
    label
        .eq_ignore_ascii_case(TITLE_LABEL)
        .then(|| &line[TITLE_LABEL.len()..])
}

fn strip_quotes(text: &str) -> &str {
    text.trim().trim_matches(['"', '“', '”']).trim()
}

/// The title as the model wrote it (its length is the prompt's to keep), quotes and ending punctuation dropped.
fn tidy_title(title: &str) -> Option<String> {
    let title = strip_quotes(title).trim_end_matches(['.', '!', '?', '…']).trim();
    (!title.is_empty() && !title.starts_with('<')).then(|| title.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` streamed `size` characters at a time: the answer, and its ending.
    fn stream(text: &str, size: usize) -> (String, Ending) {
        let mut filter = EndingFilter::default();
        let chars: Vec<char> = text.chars().collect();
        let mut answer: String = chars
            .chunks(size)
            .map(|chunk| filter.filter_delta(&chunk.iter().collect::<String>()))
            .collect();
        answer.push_str(&filter.finish_text());
        (answer, filter.read())
    }

    /// However the deltas fall, no part of the block reaches the answer.
    #[test]
    fn the_block_never_shows_however_it_is_split() {
        let text = "Budget **agreed**.\n\n<next_steps>\ntitle: Q3 budget\n- Who owns it?\n- Draft the email\n- What's at risk?\n</next_steps>\n";
        for size in 1..text.len() {
            let (answer, ending) = stream(text, size);
            assert_eq!(answer, "Budget **agreed**.", "in {size}s");
            assert_eq!(ending.title.as_deref(), Some("Q3 budget"));
            assert_eq!(
                ending.suggestions,
                ["Who owns it?", "Draft the email", "What's at risk?"]
            );
        }
    }

    #[test]
    fn an_answer_without_a_block_is_untouched() {
        let text = "Use `a < b`, or <next>:\n\n- one\n\n```\n<nex\n```\n";
        for size in 1..text.len() {
            assert_eq!(stream(text, size), (text.to_owned(), Ending::default()), "in {size}s");
        }
    }

    /// The shapes real models wrote: no title label, no list marks, numbers, quotes, the closing tag missing.
    #[test]
    fn reads_the_blocks_models_really_write() {
        let read = |block: &str| stream(&format!("Hi.\n{ENDING_OPEN}{block}"), 7).1;
        let unlabelled = read("\nLaunch decisions\n- When does it go out?\n- Who owns docs?\n</next_steps>");
        assert_eq!(unlabelled.title.as_deref(), Some("Launch decisions"));
        assert_eq!(unlabelled.suggestions.len(), 2);
        let plain = read("\nTitle: \"Beta invite.\"\nDraft it\nShorten it");
        assert_eq!(plain.title.as_deref(), Some("Beta invite"));
        assert_eq!(plain.suggestions, ["Draft it", "Shorten it"]);
        assert_eq!(
            read("\n1. \"One\"\n2. Two\n3. Three\n4. Four").suggestions,
            ["One", "Two", "Three"]
        );
        assert_eq!(read(""), Ending::default());
    }
}
