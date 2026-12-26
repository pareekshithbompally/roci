//! A device's own key, which proves who it is to the other end.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::Ed25519KeyPair;
use rustls::crypto::ring::sign::any_eddsa_type;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::sign::CertifiedKey;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Error;

/// A device's public key (its SPKI bytes): how the other end knows it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PublicKey(pub(crate) Vec<u8>);

impl PublicKey {
    pub fn write_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.0)
    }

    pub fn read_text(text: &str) -> Result<Self, Error> {
        URL_SAFE_NO_PAD.decode(text).map(Self).map_err(|_| Error::BadKey)
    }
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey({})", self.write_text())
    }
}

impl Serialize for PublicKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.write_text())
    }
}

impl<'de> Deserialize<'de> for PublicKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::read_text(&text).map_err(serde::de::Error::custom)
    }
}

/// A device's private key. The app keeps its bytes in the system's secure storage.
pub struct DeviceKey {
    pkcs8: Vec<u8>,
    public: PublicKey,
}

impl DeviceKey {
    pub fn generate() -> Result<Self, Error> {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| Error::BadKey)?;
        Self::read_bytes(pkcs8.as_ref())
    }

    /// The key kept earlier with `bytes`.
    pub fn read_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let signer = any_eddsa_type(&PrivatePkcs8KeyDer::from(bytes)).map_err(|_| Error::BadKey)?;
        let public = signer.public_key().ok_or(Error::BadKey)?;
        Ok(Self {
            pkcs8: bytes.to_vec(),
            public: PublicKey(public.to_vec()),
        })
    }

    /// What to keep in secure storage.
    pub fn bytes(&self) -> &[u8] {
        &self.pkcs8
    }

    /// The key as text, for storage that keeps only text.
    pub fn write_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.pkcs8)
    }

    pub fn read_text(text: &str) -> Result<Self, Error> {
        Self::read_bytes(&URL_SAFE_NO_PAD.decode(text).map_err(|_| Error::BadKey)?)
    }

    pub fn public_key(&self) -> &PublicKey {
        &self.public
    }

    /// The key as TLS presents it: the bare public key where a certificate would be.
    pub(crate) fn make_certified(&self) -> Result<CertifiedKey, Error> {
        let signer = any_eddsa_type(&PrivatePkcs8KeyDer::from(self.pkcs8.as_slice())).map_err(|_| Error::BadKey)?;
        Ok(CertifiedKey::new(
            vec![CertificateDer::from(self.public.0.clone())],
            signer,
        ))
    }
}
