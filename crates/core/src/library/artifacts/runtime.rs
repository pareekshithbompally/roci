//! The files a page may load: bundled, pinned (BUILDING.md), and the one list the tool and the app both read.

use std::sync::LazyLock;

use regex::Regex;

/// One bundled file: a library, or the app's stylesheet.
pub struct RuntimeFile {
    /// Its file name, as a page asks for it.
    pub name: &'static str,
    /// What it gives a page, as the tool's description tells the model.
    pub description: &'static str,
    pub bytes: &'static [u8],
}

impl RuntimeFile {
    fn is_stylesheet(&self) -> bool {
        self.name.ends_with(".css")
    }

    /// The tag a page loads it with, as the tool's description shows the model.
    pub fn write_tag(&self) -> String {
        if self.is_stylesheet() {
            format!("<link rel=\"stylesheet\" href=\"{RUNTIME_FOLDER}/{}\">", self.name)
        } else {
            format!("<script src=\"{RUNTIME_FOLDER}/{}\"></script>", self.name)
        }
    }

    /// Its text as a tag that needs no file: what an exported page holds in place of `write_tag`'s.
    fn embed(&self) -> String {
        let text = String::from_utf8_lossy(self.bytes);
        // A closing tag inside its own text would end it early.
        if self.is_stylesheet() {
            format!("<style>{}</style>", text.replace("</style", "<\\/style"))
        } else {
            format!("<script>{}</script>", text.replace("</script", "<\\/script"))
        }
    }
}

/// Where a page loads a runtime file from (`RuntimeFile::write_tag`).
pub const RUNTIME_FOLDER: &str = "runtime";

/// The app's stylesheet: a framed page loads it without asking.
pub const STYLESHEET: RuntimeFile = RuntimeFile {
    name: "roci.css",
    description: "every plain element looks like the app in light and dark with nothing set: headings, text, links, tables, buttons (`class=\"primary\"` for the main one), inputs, sliders, `<details>`, `<article>` as a card. Layout: `<main>` a readable column, `class=\"row\"`, `class=\"grid\"`, `<article class=\"stat\">` with a `<label>` and a `<strong>` figure, `class=\"tag\"`, `class=\"muted\"`. Colours only as `var(--text)`, `var(--muted)`, `var(--accent)`, `var(--axis)` for axes and guides, `var(--raised)`, `var(--line)`, and `var(--c1)` to `var(--c6)` for chart series; a canvas reads them with `getComputedStyle(document.body).getPropertyValue(\"--accent\")`",
    bytes: include_bytes!("runtime/roci.css"),
};

pub const RUNTIME_FILES: [RuntimeFile; 4] = [
    STYLESHEET,
    RuntimeFile {
        name: "react.js",
        description: "React 18.3.1, as the global `React`",
        bytes: include_bytes!("runtime/react.js"),
    },
    RuntimeFile {
        name: "react-dom.js",
        description: "ReactDOM 18.3.1, as the global `ReactDOM` (`ReactDOM.createRoot`)",
        bytes: include_bytes!("runtime/react-dom.js"),
    },
    RuntimeFile {
        name: "babel.js",
        description: "Babel 7.29.21: runs every `<script type=\"text/babel\">` in the page, so JSX works",
        bytes: include_bytes!("runtime/babel.js"),
    },
];

/// A page written whole brings its own head; anything else is a body the app frames.
fn is_whole_page(content: &str) -> bool {
    let start = content.trim_start().as_bytes();
    [&b"<!doctype"[..], b"<html"].iter().any(|tag| {
        start
            .get(..tag.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(tag))
    })
}

/// The page as it runs: a body gets the app's head and stylesheet, a whole page is used as written.
pub(super) fn frame_page(content: &str) -> String {
    if is_whole_page(content) {
        return content.to_owned();
    }
    let stylesheet = STYLESHEET.write_tag();
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n{stylesheet}\n</head>\n<body>\n{content}\n</body>\n</html>\n"
    )
}

/// The bundled file a page asks for by name.
pub fn find_runtime_file(name: &str) -> Option<&'static RuntimeFile> {
    RUNTIME_FILES.iter().find(|file| file.name == name)
}

/// A tag that loads a runtime file: a script's name is its first group, a stylesheet's its second.
static RUNTIME_TAG: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?is)<script\b[^>]*\bsrc\s*=\s*["']{RUNTIME_FOLDER}/([^"']+)["'][^>]*>\s*</script>|<link\b[^>]*\bhref\s*=\s*["']{RUNTIME_FOLDER}/([^"']+)["'][^>]*>"#
    ))
    .ok()
});

/// `page` with each runtime file it loads written into it, so it runs anywhere with no file beside it.
pub(super) fn inline_runtime(page: &str) -> String {
    let Some(tag) = RUNTIME_TAG.as_ref() else {
        return page.to_owned();
    };
    tag.replace_all(page, |found: &regex::Captures| {
        let name = found.get(1).or(found.get(2)).map_or("", |name| name.as_str());
        find_runtime_file(name).map_or_else(|| found[0].to_owned(), RuntimeFile::embed)
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_page_holds_its_libraries_and_no_runtime_path() {
        let page = "<head><link rel=\"stylesheet\" href=\"runtime/roci.css\"></head><body><script src=\"runtime/react.js\"></script>\n<script crossorigin src='runtime/react-dom.js'>\n</script><script src=\"runtime/other.js\"></script><p>runtime/ is a word</p></body>";
        let out = inline_runtime(page);
        assert!(!out.contains("runtime/re") && !out.contains("runtime/roci"));
        assert!(out.contains("<style>") && out.contains("--accent"));
        assert!(
            out.contains("runtime/other.js"),
            "a file that isn't bundled is left as written"
        );
        let asked: usize = ["react.js", "react-dom.js"]
            .iter()
            .filter_map(|name| find_runtime_file(name))
            .map(|file| file.bytes.len())
            .sum();
        let babel = find_runtime_file("babel.js").map_or(0, |file| file.bytes.len());
        assert!(out.len() > asked && out.len() < babel, "Babel wasn't asked for");
        assert!(out.contains("<p>runtime/ is a word</p>"));
        assert_eq!(inline_runtime("<p>plain</p>"), "<p>plain</p>");
    }

    #[test]
    fn a_body_is_framed_with_the_stylesheet_and_a_whole_page_is_left_as_written() {
        let framed = frame_page("<h1>Orbit</h1>");
        assert!(framed.starts_with("<!doctype html>") && framed.contains("runtime/roci.css"));
        assert!(framed.contains("<body>\n<h1>Orbit</h1>\n</body>"));
        for whole in ["<!DOCTYPE html><p>mine</p>", "\n <html><body>mine</body></html>"] {
            assert_eq!(frame_page(whole), whole);
        }
    }
}
