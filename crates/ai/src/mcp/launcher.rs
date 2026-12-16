//! The programs that launch MCP servers (`uvx`, `npx`), and where to get one that isn't installed.

/// What a missing launch command belongs to, and how to install it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launcher {
    /// What the user installs ("uv"); the command itself when it isn't a known one.
    pub tool: String,
    /// The Terminal line that installs it, when it has one.
    pub install: Option<String>,
    /// Its installation page.
    pub page: Option<String>,
}

struct KnownLauncher {
    commands: &'static [&'static str],
    tool: &'static str,
    install: Option<&'static str>,
    page: &'static str,
}

const KNOWN_LAUNCHERS: &[KnownLauncher] = &[
    KnownLauncher {
        commands: &["uvx", "uv"],
        tool: "uv",
        install: Some("curl -LsSf https://astral.sh/uv/install.sh | sh"),
        page: "https://docs.astral.sh/uv/getting-started/installation/",
    },
    KnownLauncher {
        commands: &["npx", "npm", "node"],
        tool: "Node.js",
        install: None,
        page: "https://nodejs.org/en/download",
    },
];

/// What to install to get `command`.
pub fn describe_launcher(command: &str) -> Launcher {
    let known = KNOWN_LAUNCHERS.iter().find(|known| known.commands.contains(&command));
    Launcher {
        tool: known.map_or(command, |known| known.tool).to_owned(),
        install: known.and_then(|known| known.install).map(str::to_owned),
        page: known.map(|known| known.page.to_owned()),
    }
}
