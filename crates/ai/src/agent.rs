//! The agent: one chat turn as a Rig agent run (docs/adr/0013), with step_guard and context_fit as its per-step hook,
//! citations from its sources and extras (title, follow-ups) after it.

pub mod citations;
pub mod context_fit;
pub mod extras;
pub mod r#loop;
pub mod step_guard;
