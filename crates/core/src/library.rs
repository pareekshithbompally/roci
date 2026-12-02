//! Kept files (recordings, images, attachments, library documents): one `assets` row and one folder.

use std::path::Path;

use crate::Result;

/// Reads a PDF's text, one string per page. The Mac app implements it with PDFKit (docs/adr/0002); without one,
/// PDFs are not indexed.
pub trait DocumentReader: Send + Sync {
    /// The text of each page, in order; a page with no text layer is an empty string.
    fn read_pdf_pages(&self, path: &Path) -> Result<Vec<String>>;
}
