//! Find in a meeting's page (⌘F): its chapters and transcript turns matched by search's own word rules, as ranges.

use serde::Serialize;

use super::records::MeetingDetail;
use crate::search::hybrid::read_query_terms;
use crate::search::text_search::{TextRange, find_term_ranges};

/// Where `query` matches, in the page's order: each chapter's title and line, then each transcript turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MeetingMatches {
    pub chapters: Vec<ChapterMatch>,
    pub turns: Vec<Vec<TextRange>>,
}

/// A chapter's matches in its title and its line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ChapterMatch {
    pub title: Vec<TextRange>,
    pub summary: Vec<TextRange>,
}

/// The matches of `query` in `meeting`'s chapters and turns, one entry each (empty where none); none for no words.
pub fn find_in_meeting(meeting: &MeetingDetail, query: &str) -> MeetingMatches {
    let terms = read_query_terms(query);
    if terms.is_empty() {
        return MeetingMatches::default();
    }
    let chapters = meeting
        .read_summary()
        .map(|summary| summary.chapters)
        .unwrap_or_default();
    MeetingMatches {
        chapters: chapters
            .iter()
            .map(|chapter| ChapterMatch {
                title: find_term_ranges(&chapter.title, &terms),
                summary: find_term_ranges(&chapter.summary, &terms),
            })
            .collect(),
        turns: meeting
            .read_turns()
            .iter()
            .map(|turn| find_term_ranges(&turn.text, &terms))
            .collect(),
    }
}
