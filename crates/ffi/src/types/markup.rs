//! The style PDFs are marked up in.

use roci_core::settings::markup;

/// What marking text does: a highlight in one of its colours, or a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextMark {
    Yellow,
    Green,
    Blue,
    Pink,
    Purple,
    Underline,
    Strikethrough,
}

impl From<markup::TextMark> for TextMark {
    fn from(value: markup::TextMark) -> Self {
        use markup::TextMark as C;
        match value {
            C::Yellow => Self::Yellow,
            C::Green => Self::Green,
            C::Blue => Self::Blue,
            C::Pink => Self::Pink,
            C::Purple => Self::Purple,
            C::Underline => Self::Underline,
            C::Strikethrough => Self::Strikethrough,
        }
    }
}

impl From<TextMark> for markup::TextMark {
    fn from(value: TextMark) -> Self {
        match value {
            TextMark::Yellow => Self::Yellow,
            TextMark::Green => Self::Green,
            TextMark::Blue => Self::Blue,
            TextMark::Pink => Self::Pink,
            TextMark::Purple => Self::Purple,
            TextMark::Underline => Self::Underline,
            TextMark::Strikethrough => Self::Strikethrough,
        }
    }
}

/// A colour of a drawing, a shape or a text box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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

impl From<markup::InkColor> for InkColor {
    fn from(value: markup::InkColor) -> Self {
        use markup::InkColor as C;
        match value {
            C::Black => Self::Black,
            C::Grey => Self::Grey,
            C::White => Self::White,
            C::Red => Self::Red,
            C::Orange => Self::Orange,
            C::Yellow => Self::Yellow,
            C::Green => Self::Green,
            C::Blue => Self::Blue,
            C::Purple => Self::Purple,
        }
    }
}

impl From<InkColor> for markup::InkColor {
    fn from(value: InkColor) -> Self {
        match value {
            InkColor::Black => Self::Black,
            InkColor::Grey => Self::Grey,
            InkColor::White => Self::White,
            InkColor::Red => Self::Red,
            InkColor::Orange => Self::Orange,
            InkColor::Yellow => Self::Yellow,
            InkColor::Green => Self::Green,
            InkColor::Blue => Self::Blue,
            InkColor::Purple => Self::Purple,
        }
    }
}

/// The style the next mark is made in; no border or fill: none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct MarkupStyle {
    pub text_mark: TextMark,
    pub border: Option<InkColor>,
    pub fill: Option<InkColor>,
    pub line_width: u32,
    pub text_size: u32,
}

impl From<markup::MarkupStyle> for MarkupStyle {
    fn from(style: markup::MarkupStyle) -> Self {
        Self {
            text_mark: style.text_mark.into(),
            border: style.border.map(Into::into),
            fill: style.fill.map(Into::into),
            line_width: style.line_width,
            text_size: style.text_size,
        }
    }
}

impl From<MarkupStyle> for markup::MarkupStyle {
    fn from(style: MarkupStyle) -> Self {
        Self {
            text_mark: style.text_mark.into(),
            border: style.border.map(Into::into),
            fill: style.fill.map(Into::into),
            line_width: style.line_width,
            text_size: style.text_size,
        }
    }
}
