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

/// Which link a documented link is (Settings › Integrations › URL actions words each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlActionKind {
    Record,
    Stop,
    Ask,
    Meeting,
    Show,
    Settings,
}

/// The question an `ask` link takes after `q=`, and a meeting link's id, as the documented links show them.
const ASK_SUFFIX: &str = "ask?q=";
const MEETING_ID_PLACEHOLDER: &str = "<id>";

/// The app's links for other apps, in the order Settings lists them, built with the app's `scheme`.
pub fn list_url_action_links(scheme: &str) -> Vec<(UrlActionKind, String)> {
    [
        (UrlActionKind::Record, "record".to_string()),
        (UrlActionKind::Stop, "stop".to_string()),
        (UrlActionKind::Ask, ASK_SUFFIX.to_string()),
        (UrlActionKind::Meeting, format!("meeting/{MEETING_ID_PLACEHOLDER}")),
        (UrlActionKind::Show, "show".to_string()),
        (UrlActionKind::Settings, "settings".to_string()),
    ]
    .into_iter()
    .map(|(kind, path)| (kind, format!("{scheme}://{path}")))
    .collect()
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

    // T2: every link Settings documents parses to its own action, once its question or meeting id is filled in.
    #[test]
    fn documented_links_parse_to_their_actions() {
        for (kind, link) in list_url_action_links("roci") {
            let filled = link
                .replace(MEETING_ID_PLACEHOLDER, "m1")
                .replace(ASK_SUFFIX, "ask?q=hi");
            let action = parse_url_action(&filled, "roci").unwrap_or_else(|| panic!("{link}"));
            let parsed = match action {
                UrlAction::Record => UrlActionKind::Record,
                UrlAction::Stop => UrlActionKind::Stop,
                UrlAction::Ask { .. } => UrlActionKind::Ask,
                UrlAction::Meeting { .. } => UrlActionKind::Meeting,
                UrlAction::Show => UrlActionKind::Show,
                UrlAction::Settings => UrlActionKind::Settings,
            };
            assert_eq!(parsed, kind, "{link}");
        }
    }
}
