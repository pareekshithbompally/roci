//! Anthropic's Messages API through Rig's own client.

use rig_core::driver::Model;
use rig_core::providers::anthropic::{AnthropicConfig, Messages};
use roci_core::models::registry::sources::ResolvedModel;
use serde_json::Value;

/// The resolved model on Anthropic's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Messages> {
    make_model(&resolved.api_key, &resolved.model_id, None)
}

/// The model `model_id` with `api_key`, at `base_url` when given (tests), else Anthropic's own.
pub(crate) fn make_model(api_key: &str, model_id: &str, base_url: Option<&str>) -> Model<Messages> {
    let config = AnthropicConfig::new(api_key.to_string());
    let config = match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    };
    config.connect(super::http()).completion(model_id)
}

/// Whether the reply `raw` is only paused (a long web search): sent back as it is, the model goes on with it.
pub(crate) fn is_paused(raw: &Value) -> bool {
    raw["stop_reason"] == "pause_turn"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::AgentEvent;
    use crate::agent::r#loop::{ChatMessage, ChatRequest, stream_chat};
    use crate::providers::test_server::{Reply, serve};
    use crate::providers::{ReasoningEffort, make_chat_settings};
    use crate::tools::testing::chat_context;
    use futures::StreamExt;
    use rig_core::completion::CompletionRequest;
    use roci_core::models::Catalog;
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use serde_json::json;

    #[tokio::test]
    async fn every_chat_asks_for_the_prompt_cache() {
        let model_id = rig_core::providers::anthropic::CLAUDE_SONNET_4_6;
        let server = serve(vec![Reply::json(
            200,
            json!({
                "id": "msg_1", "type": "message", "role": "assistant", "model": model_id,
                "content": [{ "type": "text", "text": "Hi." }], "stop_reason": "end_turn",
                "usage": { "input_tokens": 3, "output_tokens": 2 }
            }),
        )])
        .await;
        let resolved = ResolvedModel {
            model_id: model_id.into(),
            provider: "anthropic".into(),
            api_key: "sk-ant".into(),
            base_url: String::new(),
            model: SavedModel::new(model_id),
            provider_config: ModelProvider::default(),
        };
        let settings = make_chat_settings(&resolved, ReasoningEffort::ProviderDefault, &Catalog::empty());
        let model = make_model("sk-ant", model_id, Some(&server.root()));
        let mut request = settings.apply(CompletionRequest::new("Hello").preamble("Be brief."));
        request.cache_points = vec![rig_core::completion::CachePoint::System];
        let reply = model.call(request).await;
        assert!(reply.is_ok(), "{reply:?}");
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/messages");
        assert_eq!(sent.json()["cache_control"], json!({ "type": "ephemeral" }));
        assert_eq!(
            sent.json()["system"][0]["cache_control"],
            json!({ "type": "ephemeral" })
        );
        assert_eq!(sent.header("x-api-key"), Some("sk-ant"));
    }

    /// One streamed reply: the result of search `found`, its text, then search `running`, which pauses it.
    fn stream_reply(model_id: &str, found: Option<&str>, text: &str, running: Option<&str>) -> Reply {
        let mut blocks = Vec::new();
        blocks.extend(found.map(|id| {
            let page =
                json!({ "type": "web_search_result", "url": "https://x.dev", "title": "X", "encrypted_content": "e" });
            (
                json!({ "type": "web_search_tool_result", "tool_use_id": id, "content": [page] }),
                None,
            )
        }));
        let delta = json!({ "type": "text_delta", "text": text });
        blocks.push((json!({ "type": "text", "text": "" }), Some(delta)));
        blocks.extend(running.map(|id| {
            let delta = json!({ "type": "input_json_delta", "partial_json": "{\"query\":\"rig\"}" });
            let search = json!({ "type": "server_tool_use", "id": id, "name": "web_search", "input": {} });
            (search, Some(delta))
        }));
        let mut events = vec![json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": model_id, "content": [],
            "stop_reason": null, "usage": { "input_tokens": 3, "output_tokens": 1 }
        } })];
        for (index, (block, delta)) in blocks.into_iter().enumerate() {
            events.push(json!({ "type": "content_block_start", "index": index, "content_block": block }));
            events.extend(delta.map(|d| json!({ "type": "content_block_delta", "index": index, "delta": d })));
            events.push(json!({ "type": "content_block_stop", "index": index }));
        }
        let stop_reason = if running.is_some() { "pause_turn" } else { "end_turn" };
        events.extend([
            json!({ "type": "message_delta", "delta": { "stop_reason": stop_reason }, "usage": { "output_tokens": 2 } }),
            json!({ "type": "message_stop" }),
        ]);
        Reply::sse(&events)
    }

    /// Streams one chat reply from `replies` → the answer, its output tokens and what was sent.
    async fn stream_answer(replies: Vec<Reply>) -> (String, Option<u64>, Vec<serde_json::Value>) {
        let model_id = rig_core::providers::anthropic::CLAUDE_SONNET_4_6;
        let server = serve(replies).await;
        let model = make_model("sk-ant", model_id, Some(&server.root()));
        let mut request = ChatRequest::new(
            model.into(),
            "Be brief.".into(),
            vec![ChatMessage {
                role: "user".into(),
                parts: vec![json!({ "type": "text", "text": "Search" })],
                ..ChatMessage::default()
            }],
            chat_context().0,
        );
        request.web_search = true;
        let events: Vec<AgentEvent> = stream_chat(request).collect().await;
        let sent = server.requests().iter().map(|r| r.json()).collect();
        let output_tokens = events.iter().rev().find_map(|event| match event {
            AgentEvent::CallFinished { usage } => Some(usage.output_tokens),
            _ => None,
        });
        match events.into_iter().last() {
            Some(AgentEvent::Finished { text, .. }) => (text, output_tokens.flatten(), sent),
            other => panic!("{other:?}"),
        }
    }

    // A long web search pauses the reply: the answer ends partway unless the paused reply is sent back as it is.
    #[tokio::test]
    async fn a_paused_reply_goes_on_to_its_end() {
        let model_id = rig_core::providers::anthropic::CLAUDE_SONNET_4_6;
        let (text, output_tokens, sent) = stream_answer(vec![
            stream_reply(model_id, None, "Searching. ", Some("srvtoolu_1")),
            stream_reply(model_id, Some("srvtoolu_1"), "Once more. ", Some("srvtoolu_2")),
            stream_reply(model_id, Some("srvtoolu_2"), "Found it.", None),
        ])
        .await;
        assert_eq!(text, "Searching. Once more. Found it.");
        assert_eq!(output_tokens, Some(6));
        assert_eq!(sent.len(), 3);
        // Both paused replies go back whole and in order, the last one's search still running.
        let messages = sent[2]["messages"].as_array().unwrap();
        let kinds = |message: &Value| -> Vec<Value> {
            message["content"]
                .as_array()
                .unwrap()
                .iter()
                .map(|block| block["type"].clone())
                .collect()
        };
        assert_eq!(messages.len(), 3);
        assert_eq!(kinds(&messages[1]), ["text", "server_tool_use"]);
        assert_eq!(
            kinds(&messages[2]),
            ["web_search_tool_result", "text", "server_tool_use"]
        );
        assert_eq!(messages[2]["content"][2]["id"], "srvtoolu_2");
    }
}
