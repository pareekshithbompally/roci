//! The style a PDF was last marked up in, for the next mark (Knowledge's markup bar).

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::keys::SettingKey;
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::{Error, Result};

/// What marking text does: a highlight in one of its colours, or a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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

/// The line widths and text sizes a mark can have, in points.
const LINE_WIDTHS: RangeInclusive<u32> = 1..=20;
const TEXT_SIZES: RangeInclusive<u32> = 6..=72;

/// The style the next mark is made in. A field saved before it existed, or that can't be read, is its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarkupStyle {
    pub text_mark: TextMark,
    /// None: no border.
    pub border: Option<InkColor>,
    /// None: not filled.
    pub fill: Option<InkColor>,
    pub line_width: u32,
    pub text_size: u32,
}

impl Default for MarkupStyle {
    fn default() -> Self {
        Self {
            text_mark: TextMark::Yellow,
            border: Some(InkColor::Red),
            fill: None,
            line_width: 2,
            text_size: 14,
        }
    }
}

impl MarkupStyle {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        if !LINE_WIDTHS.contains(&self.line_width) || !TEXT_SIZES.contains(&self.text_size) {
            return Err(Error::InvalidInput("that line width or text size can't be used".into()));
        }
        let key = SettingKey::PdfMarkup;
        Ok(vec![
            Patch::set_at(key, &["textMark"], self.text_mark),
            Patch::set_at(key, &["border"], self.border),
            Patch::set_at(key, &["fill"], self.fill),
            Patch::set_at(key, &["lineWidth"], self.line_width),
            Patch::set_at(key, &["textSize"], self.text_size),
        ])
    }
}

/// The saved style; the default while none that can be read is saved.
pub fn read_markup_style(settings: &SettingValues) -> MarkupStyle {
    get_value(settings, SettingKey::PdfMarkup)
        .and_then(|value| MarkupStyle::deserialize(value).ok())
        .unwrap_or_default()
}
