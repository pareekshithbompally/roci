//! Providers' API keys, kept the way Chromium keeps saved passwords: each one AES-256-GCM-encrypted in its provider's row
//! (`providers.api_key`), under a random key that is one Keychain item (`KeychainItem`, given at startup). The Keychain is
//! read once per run and only when a key is read or saved; the item is made with the first key ever saved. So macOS asks
//! at most once (again only after a rebuild changes the app's signature). A provider's settings never hold its key on
//! disk: the API-key field is blanked as the row is saved and filled as it's read.

use std::sync::OnceLock;

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

use crate::{Error, KeychainItem, Result};

/// `errSecItemNotFound`: no encryption key yet.
const NOT_FOUND: i32 = -25300;
/// AES-256's key length, in bytes.
const KEY_LEN: usize = 32;
/// AES-GCM's nonce, stored before the ciphertext.
const NONCE_LEN: usize = 12;
/// The provider setting that holds its API key.
pub const KEY_SETTING: &str = "api-key";

/// Seals and opens API keys under the Keychain item's key, read from the Keychain at most once.
pub struct Secrets {
    item: Option<KeychainItem>,
    cipher: OnceLock<Aes256Gcm>,
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Secrets")
            .field("item", &self.item)
            .finish_non_exhaustive()
    }
}

impl Secrets {
    /// Keys sealed under `item`'s key, which is read from (or, with the first key saved, made in) the Keychain.
    pub fn new(item: KeychainItem) -> Self {
        Self {
            item: Some(item),
            cipher: OnceLock::new(),
        }
    }

    /// Keys sealed under `key`, with no Keychain: for tests and tools that must not touch the user's Keychain.
    pub fn from_key(key: [u8; KEY_LEN]) -> Self {
        let cipher = OnceLock::new();
        let _ = cipher.set(Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key)));
        Self { item: None, cipher }
    }

    /// `key` encrypted for its provider's row.
    pub fn seal_key(&self, key: &str) -> Result<Vec<u8>> {
        seal_bytes(self.load_cipher(true)?, key.as_bytes())
    }

    /// The key a provider's row holds.
    pub fn open_key(&self, sealed: &[u8]) -> Result<String> {
        String::from_utf8(open_bytes(self.load_cipher(false)?, sealed)?)
            .map_err(|_| Error::Keychain("API key is not text".into()))
    }

    /// The Keychain's encryption key; `create` makes and saves one when there is none yet (the first key ever saved).
    fn load_cipher(&self, create: bool) -> Result<&Aes256Gcm> {
        if let Some(cipher) = self.cipher.get() {
            return Ok(cipher);
        }
        let item = self
            .item
            .as_ref()
            .ok_or_else(|| Error::Keychain("no Keychain item".into()))?;
        let key = read_keychain_key(item, create)?;
        if key.len() != KEY_LEN {
            return Err(Error::Keychain("the Keychain item's key has the wrong length".into()));
        }
        Ok(self
            .cipher
            .get_or_init(|| Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key))))
    }
}

#[cfg(target_os = "macos")]
fn read_keychain_key(item: &KeychainItem, create: bool) -> Result<Vec<u8>> {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    match get_generic_password(&item.service, &item.account) {
        Ok(encoded) => STANDARD
            .decode(encoded)
            .map_err(|e| Error::Keychain(format!("the Keychain item's key is unreadable: {e}"))),
        Err(e) if e.code() == NOT_FOUND && create => {
            let key = Aes256Gcm::generate_key(OsRng).to_vec();
            set_generic_password(&item.service, &item.account, STANDARD.encode(&key).as_bytes())
                .map_err(|e| Error::Keychain(format!("Keychain save: {e}")))?;
            Ok(key)
        }
        Err(e) => Err(Error::Keychain(format!("Keychain read: {e}"))),
    }
}

#[cfg(not(target_os = "macos"))]
fn read_keychain_key(_item: &KeychainItem, _create: bool) -> Result<Vec<u8>> {
    let _ = NOT_FOUND;
    Err(Error::Unavailable("the Keychain is only on Apple platforms".into()))
}

/// `plaintext` under a fresh nonce: the nonce, then the ciphertext.
fn seal_bytes(cipher: &Aes256Gcm, plaintext: &[u8]) -> Result<Vec<u8>> {
    let nonce = Aes256Gcm::generate_nonce(OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| Error::Keychain("API key encryption failed".into()))?;
    Ok([nonce.as_slice(), &ciphertext].concat())
}

/// The plaintext `seal_bytes` made; damaged or foreign data is an error.
fn open_bytes(cipher: &Aes256Gcm, sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() < NONCE_LEN {
        return Err(Error::Keychain("API key is damaged".into()));
    }
    let (nonce, ciphertext) = sealed.split_at(NONCE_LEN);
    cipher
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| Error::Keychain("API key can't be decrypted with the Keychain item's key".into()))
}

/// The key typed into a provider's settings JSON (its API-key field), if any.
pub fn read_key_in_settings(data: Option<&str>) -> Option<String> {
    let json: Value = serde_json::from_str(data?).ok()?;
    let value = find_key_field(&json)?.as_str()?.trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// The settings JSON with its API-key field set to `key` (empty for disk). JSON that can't be read is returned as it is.
pub fn write_key_in_settings(data: Option<String>, key: &str) -> Option<String> {
    let text = data?;
    let Ok(mut json) = serde_json::from_str::<Value>(&text) else {
        return Some(text);
    };
    let Some(settings) = json.get_mut("settings").and_then(Value::as_array_mut) else {
        return Some(text);
    };
    for setting in settings
        .iter_mut()
        .filter(|s| s.get("key").and_then(Value::as_str) == Some(KEY_SETTING))
    {
        if let Some(props) = setting.get_mut("controller_props").and_then(Value::as_object_mut) {
            props.insert("value".into(), Value::String(key.to_string()));
        }
    }
    Some(json.to_string())
}

/// The API-key field's value in a provider's settings JSON.
fn find_key_field(json: &Value) -> Option<&Value> {
    json.get("settings")?
        .as_array()?
        .iter()
        .find(|s| s.get("key").and_then(Value::as_str) == Some(KEY_SETTING))?
        .get("controller_props")?
        .get("value")
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"{"settings":[{"key":"api-key","controller_props":{"value":"sk-1"}},{"key":"other","controller_props":{"value":"x"}}]}"#;

    #[test]
    fn sealed_keys_open_with_their_key_only_and_any_change_is_refused() {
        let cipher = Aes256Gcm::new(&Aes256Gcm::generate_key(OsRng));
        let sealed = seal_bytes(&cipher, b"{\"openai\":\"sk-1\"}").unwrap();
        assert_eq!(open_bytes(&cipher, &sealed).unwrap(), b"{\"openai\":\"sk-1\"}");
        assert_ne!(
            seal_bytes(&cipher, b"same").unwrap(),
            seal_bytes(&cipher, b"same").unwrap()
        );
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(open_bytes(&cipher, &tampered).is_err());
        assert!(open_bytes(&Aes256Gcm::new(&Aes256Gcm::generate_key(OsRng)), &sealed).is_err());
        assert!(open_bytes(&cipher, &sealed[..NONCE_LEN - 1]).is_err());
    }

    #[test]
    fn the_key_field_is_read_and_blanked_and_nothing_else_changes() {
        assert_eq!(read_key_in_settings(Some(DATA)).as_deref(), Some("sk-1"));
        let blanked = write_key_in_settings(Some(DATA.into()), "").unwrap();
        assert_eq!(read_key_in_settings(Some(&blanked)), None);
        assert!(blanked.contains(r#""value":"x""#));
    }

    #[test]
    fn secrets_from_a_key_seal_and_open_without_the_keychain() {
        let secrets = Secrets::from_key([1; KEY_LEN]);
        let sealed = secrets.seal_key("sk-test").unwrap();
        assert_eq!(secrets.open_key(&sealed).unwrap(), "sk-test");
        assert_eq!(
            Secrets::from_key([2; KEY_LEN]).open_key(&sealed).unwrap_err().code(),
            "keychain"
        );
    }
}
