//! Model providers, one file each, as Rig completion models: cloud APIs, OpenAI-compatible servers, llama-server, the
//! in-process llama.cpp engine and Apple's on-device model.

pub mod anthropic;
pub mod apple_on_device;
pub mod gemini;
pub mod groq;
pub mod llama_local;
pub mod llama_server;
pub mod mistral;
pub mod openai;
pub mod openai_compatible;
