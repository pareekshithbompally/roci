// arch/canary/capabilities.cpp - Canary multitask AED capability defaults.

#include "canary.h"

namespace transcribe::canary {

void apply_family_invariants(transcribe_model & model) {
    transcribe_capabilities & caps = model.caps;

    caps.native_sample_rate = 16000;

    // Canary is a multitask AED. The runtime advertises translate=true at the
    // family default; the GGUF's stt.capability.translate value (read by
    // read_capability_kv after this call) overrides per-variant. Exact
    // directions are an optional GGUF contract in stt.translation.pairs.
    caps.supports_translate = true;

    // Timestamps out of scope. Advertise NONE; the GGUF KV
    // stt.capability.timestamps overrides this once the path is wired up.
    caps.max_timestamp_kind = TRANSCRIBE_TIMESTAMPS_NONE;

    // Feature bits: cancellation is wired at the run level. Canary
    // exposes a runtime PNC toggle via the multitask prompt's pnc /
    // nopnc token slot; the generic transcribe_run_params::pnc enum routes
    // there. ITN and candidate languages are canary2's, set in load().
    transcribe::set_feature(&model, TRANSCRIBE_FEATURE_CANCELLATION, true);
    transcribe::set_feature(&model, TRANSCRIBE_FEATURE_PNC, true);
}

}  // namespace transcribe::canary
