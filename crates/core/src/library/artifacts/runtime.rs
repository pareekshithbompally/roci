//! The libraries a page may load: bundled, pinned (BUILDING.md), and the one list the tool and the app both read.

use std::sync::LazyLock;

use regex::Regex;

/// One bundled library.
pub struct RuntimeFile {
    /// Its file name, as a page asks for it.
    pub name: &'static str,
    /// What it gives a page, as the tool's description tells the model.
    pub description: &'static str,
    pub bytes: &'static [u8],
}

/// Where a page loads a runtime file from: `<script src="runtime/react.js"></script>`.
pub const RUNTIME_FOLDER: &str = "runtime";

pub const RUNTIME_FILES: [RuntimeFile; 3] = [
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

/// The bundled file a page asks for by name.
pub fn find_runtime_file(name: &str) -> Option<&'static RuntimeFile> {
    RUNTIME_FILES.iter().find(|file| file.name == name)
}

/// A script tag that loads a runtime file; its first group is the file's name.
static RUNTIME_TAG: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?is)<script\b[^>]*\bsrc\s*=\s*["']{RUNTIME_FOLDER}/([^"']+)["'][^>]*>\s*</script>"#
    ))
    .ok()
});

/// `page` with each runtime file it loads written into it, so it runs anywhere with no file beside it.
pub(super) fn inline_runtime(page: &str) -> String {
    let Some(tag) = RUNTIME_TAG.as_ref() else {
        return page.to_owned();
    };
    let mut out = page.to_owned();
    for file in &RUNTIME_FILES {
        // A closing tag inside the library's own text would end the script early.
        let code = String::from_utf8_lossy(file.bytes).replace("</script", "<\\/script");
        let script = format!("<script>{code}</script>");
        out = tag
            .replace_all(&out, |found: &regex::Captures| {
                if &found[1] == file.name {
                    script.clone()
                } else {
                    found[0].to_owned()
                }
            })
            .into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_page_holds_its_libraries_and_no_runtime_path() {
        let page = "<body><script src=\"runtime/react.js\"></script>\n<script crossorigin src='runtime/react-dom.js'>\n</script><p>runtime/ is a word</p></body>";
        let out = inline_runtime(page);
        assert!(!out.contains("src=\"runtime/") && !out.contains("src='runtime/"));
        assert!(out.len() > RUNTIME_FILES[0].bytes.len() + RUNTIME_FILES[1].bytes.len());
        assert!(out.len() < RUNTIME_FILES[2].bytes.len(), "Babel wasn't asked for");
        assert!(out.contains("<p>runtime/ is a word</p>"));
        assert_eq!(inline_runtime("<p>plain</p>"), "<p>plain</p>");
    }
}
