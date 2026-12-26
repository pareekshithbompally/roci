//! The pairing link a host shows as a QR code, and the one code it accepts.

use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::{Error, PublicKey};

/// How long a shown code can be used.
pub const CODE_LIFE: Duration = Duration::from_secs(5 * 60);

/// Everything a new device needs to find and trust one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub host_name: String,
    pub host_key: PublicKey,
    /// `host:port`, the closest network first.
    pub addresses: Vec<String>,
    pub code: String,
}

impl Invite {
    /// The invite as a link the phone's own camera can open the app with.
    pub fn write_link(&self, scheme: &str) -> Result<String, Error> {
        let json = serde_json::to_vec(self).map_err(|_| Error::BadInvite)?;
        Ok(format!("{scheme}://pair?invite={}", URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn read_link(link: &str, scheme: &str) -> Result<Self, Error> {
        let text = link
            .strip_prefix(scheme)
            .and_then(|rest| rest.strip_prefix("://pair?invite="))
            .ok_or(Error::BadInvite)?;
        let json = URL_SAFE_NO_PAD.decode(text).map_err(|_| Error::BadInvite)?;
        serde_json::from_slice(&json).map_err(|_| Error::BadInvite)
    }
}

/// The code on screen: it pairs one device, once, while it lasts.
pub(crate) struct PairingCode {
    code: String,
    shown_at: Instant,
}

impl PairingCode {
    pub(crate) fn make(now: Instant) -> Result<Self, Error> {
        let mut bytes = [0; 16];
        SystemRandom::new().fill(&mut bytes).map_err(|_| Error::BadKey)?;
        Ok(Self {
            code: URL_SAFE_NO_PAD.encode(bytes),
            shown_at: now,
        })
    }

    pub(crate) fn text(&self) -> &str {
        &self.code
    }

    fn accepts(&self, code: &str, now: Instant) -> bool {
        self.code == code && now.duration_since(self.shown_at) < CODE_LIFE
    }

    /// Uses up the shown code if `code` is it; a wrong guess leaves it for the right device.
    pub(crate) fn spend(shown: &mut Option<Self>, code: &str, now: Instant) -> bool {
        let accepted = shown.as_ref().is_some_and(|shown| shown.accepts(code, now));
        if accepted {
            *shown = None;
        }
        accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // L1: a code pairs one device, and only while it lasts.
    #[test]
    fn a_code_works_once_and_runs_out() {
        let now = Instant::now();
        let code = PairingCode::make(now).unwrap();
        let text = code.text().to_owned();
        let mut shown = Some(code);
        assert!(!PairingCode::spend(&mut shown, "wrong", now));
        assert!(!PairingCode::spend(&mut shown, &text, now + CODE_LIFE));
        assert!(PairingCode::spend(&mut shown, &text, now + CODE_LIFE / 2));
        assert!(!PairingCode::spend(&mut shown, &text, now + CODE_LIFE / 2));
    }
}
