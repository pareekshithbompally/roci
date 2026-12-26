//! A company's own list of voices, as a Rig wire: Rig has no such operation, so it is declared here in Rig's own way.

use std::convert::Infallible;

use rig_core::driver::Model;
use rig_core::error::{EncodeError, ProviderError};
use rig_core::http_client::Request;
use rig_core::operation::Whole;
use rig_core::wire::document::Unreassembled;
use rig_core::wire::{
    Body, Call, Decoder, Descriptor, Encoded, Flow, Framing, Free, Mode, Operation, Out, Secret, Wire, WireEvent,
    WireFrame,
};
use roci_core::speech::VoiceOption;
use serde_json::Value;

use super::audio::to_audio_error;
use crate::{Error, Result};

/// Roci's own bound on a list that never ends: no company is near it.
const MAX_PAGES: usize = 100;

/// Lists a company's voices, one page a call.
pub(crate) struct VoiceListing;

/// One page of voices, and the cursor of the page after it (None: the last).
#[derive(Debug, Default)]
pub(crate) struct VoicePage {
    pub(crate) voices: Vec<VoiceOption>,
    pub(crate) next: Option<String>,
}

impl Operation for VoiceListing {
    /// The cursor of the page to read: None for the first.
    type Request = Option<String>;
    type Event = Infallible;
    type End = VoicePage;
    type Response = VoicePage;
    type Fold = Whole<Self>;
    type Emit = Free;

    fn fold(_request: &Self::Request, _call: &mut Call<'_>) -> Self::Fold {
        Whole::new()
    }
}

/// Where a company lists its voices, and how a page of them reads.
#[derive(Clone)]
pub(crate) struct VoiceListWire {
    pub(crate) provider: &'static str,
    pub(crate) url: String,
    /// The header that carries the key, and its value.
    pub(crate) auth: (&'static str, Secret),
    /// The first page's query: how many voices a page holds, where the company takes that.
    pub(crate) query: &'static str,
    /// The query field that takes a page's cursor.
    pub(crate) cursor: &'static str,
    /// The voices in the reply; None when it isn't a list of them.
    pub(crate) read_page: fn(&Value) -> Option<VoicePage>,
}

impl VoiceListWire {
    /// Every voice, page after page, on the transport Rig's own media clients share. Part of a list is a failure.
    pub(crate) async fn fetch(self) -> Result<Vec<VoiceOption>> {
        let provider = self.provider;
        let model = Model::new(self, rig_reqwest::shared());
        let mut voices = Vec::new();
        let mut cursor = None;
        for _ in 0..MAX_PAGES {
            let page = model.call(cursor.clone()).await.map_err(to_audio_error)?;
            voices.extend(page.voices);
            if page.next.is_none() {
                return Ok(voices);
            }
            // The same page again would never end.
            if page.next == cursor {
                break;
            }
            cursor = page.next;
        }
        Err(Error::InvalidOutput(format!("{provider}'s list of voices never ends")))
    }
}

impl Wire for VoiceListWire {
    type Op = VoiceListing;
    type Payload = Encoded;
    type Frame = WireFrame;
    type Event = Vec<u8>;
    type Decoder<'id> = VoiceListDecoder;
    type Reassembler = Unreassembled;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(self.provider)
    }

    fn encode(&self, cursor: Option<String>, _mode: Mode) -> std::result::Result<Encoded, EncodeError> {
        let mut url = reqwest::Url::parse(&self.url).map_err(EncodeError::request)?;
        url.set_query(Some(self.query).filter(|query| !query.is_empty()));
        if let Some(cursor) = cursor {
            url.query_pairs_mut().append_pair(self.cursor, &cursor);
        }
        let (header, key) = &self.auth;
        let request = Request::get(url.as_str())
            .header(*header, key.expose())
            .body(Body::empty())
            .map_err(EncodeError::request)?;
        Ok(Encoded::new(request, Framing::Whole))
    }

    fn decoder<'id>(&self) -> Self::Decoder<'id> {
        VoiceListDecoder(self.read_page)
    }
}

pub(crate) struct VoiceListDecoder(fn(&Value) -> Option<VoicePage>);

impl<'id> Decoder<'id, VoiceListing> for VoiceListDecoder {
    type Event = Vec<u8>;

    fn classify(&self, frame: WireFrame) -> WireEvent<Vec<u8>> {
        WireEvent::Known(frame.into_bytes())
    }

    fn decode(&mut self, reply: Vec<u8>, out: Out<'id, VoiceListing>) -> std::result::Result<Flow, ProviderError> {
        let reply: Value = serde_json::from_slice(&reply)?;
        let page = (self.0)(&reply).ok_or_else(|| ProviderError::Response("the reply lists no voices".into()))?;
        Ok(out.end(page))
    }
}

/// A page's voices under `field`, each read by `read_voice`; None when the field isn't a list.
pub(crate) fn read_voices(
    reply: &Value,
    field: &str,
    read_voice: fn(&Value) -> Option<VoiceOption>,
) -> Option<Vec<VoiceOption>> {
    Some(reply[field].as_array()?.iter().filter_map(read_voice).collect())
}

/// A field's text; None when it is missing or empty.
pub(crate) fn read_text(value: &Value) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(str::to_owned)
}
