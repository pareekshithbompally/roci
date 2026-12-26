//! The style PDFs are marked up in.

use serde::{Deserialize, Serialize};

/// What marking text does: a highlight in one of its colours, or a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TextMark {
    Yellow,
    Green,
    Blue,
    Pink,
    Purple,
    Underline,
    Strikethrough,
}

/// A colour of a drawing, a shape or a text box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum InkColor {
    Black,
    Grey,
    White,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
}

/// The style the next mark is made in; no border or fill: none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MarkupStyle {
    pub text_mark: TextMark,
    pub border: Option<InkColor>,
    pub fill: Option<InkColor>,
    pub line_width: u32,
    pub text_size: u32,
}
