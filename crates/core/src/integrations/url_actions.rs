//! The app's own links (`<scheme>://record`, `stop`, `show`, `settings`, `ask?q=…`, `meeting/<id>`), from other apps,
//! Shortcuts and the old app's links. The app runs what they ask for.

use reqwest::Url;

/// What one link asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlAction {
    /// Start recording.
    Record,
    /// Stop recording and transcribe.
    Stop,
    /// Bring the app forward.
    Show,
    /// Open Settings.
    Settings,
    /// Ask in a new chat.
    Ask { question: String },
    /// Open a meeting.
    Meeting { id: String },
}

/// The action `url` asks for, when it is one of the app's links (`scheme`, case ignored); None for anything else.
pub fn parse_url_action(url: &str, scheme: &str) -> Option<UrlAction> {
    let url = Url::parse(url.trim()).ok()?;
    if !url.scheme().eq_ignore_ascii_case(scheme) {
        return None;
    }
    let action = match url.host_str()?.to_ascii_lowercase().as_str() {
        "record" => UrlAction::Record,
        "stop" => UrlAction::Stop,
        "show" => UrlAction::Show,
        "settings" => UrlAction::Settings,
        "ask" => UrlAction::Ask {
            question: read_question(&url)?,
        },
        "meeting" => UrlAction::Meeting {
            id: read_meeting_id(&url)?,
        },
        _ => return None,
    };
    Some(action)
}

/// `q`, trimmed; None when missing or blank.
fn read_question(url: &Url) -> Option<String> {
    let (_, q) = url.query_pairs().find(|(key, _)| key == "q")?;
    let q = q.trim();
    (!q.is_empty()).then(|| q.to_string())
}

/// The one path segment of `<scheme>://meeting/<id>`.
fn read_meeting_id(url: &Url) -> Option<String> {
    let mut segments = url.path_segments()?.filter(|s| !s.is_empty());
    let id = segments.next()?;
    segments.next().is_none().then(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: each link the app documents runs its action; anything else (another scheme, a blank question, a meeting
    // path with more than an id, an unknown action) runs nothing.
    #[test]
    fn links_parse_to_their_actions_and_nothing_else() {
        let ask = |q: &str| Some(UrlAction::Ask { question: q.into() });
        let cases = [
            ("roci://record", Some(UrlAction::Record)),
            ("ROCI://Stop", Some(UrlAction::Stop)),
            ("roci://show", Some(UrlAction::Show)),
            ("roci://settings", Some(UrlAction::Settings)),
            ("roci://ask?q=What%20did%20we%20decide%3F", ask("What did we decide?")),
            ("roci://ask?q=+plan+for+Q3+", ask("plan for Q3")),
            ("roci://meeting/m-42", Some(UrlAction::Meeting { id: "m-42".into() })),
            ("roci://ask?q=%20", None),
            ("roci://ask", None),
            ("roci://meeting/a/b", None),
            ("roci://meeting", None),
            ("roci://open", None),
            ("other://record", None),
            ("not a url", None),
        ];
        for (url, action) in cases {
            assert_eq!(parse_url_action(url, "roci"), action, "{url}");
        }
    }
}
