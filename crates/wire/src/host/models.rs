//! From the backend's models types to the wire's, and back.

use roci_ai::providers as ai_providers;
use roci_core::models::registry::records;
use roci_core::models::registry::sources;
use roci_core::models::registry::spine;
use roci_core::settings::engine as core_engine;
use roci_core::settings::providers as core_providers;
use roci_core::speech::{self, marks};

use crate::*;

impl From<roci_api::LocalModelInfo> for LocalModelInfo {
    fn from(model: roci_api::LocalModelInfo) -> Self {
        Self {
            id: model.id,
            name: model.name,
            repository: model.repository,
            page_url: model.page_url,
            maker: model.maker,
            kind: model.kind.into(),
            streams: model.streams,
            languages: model.languages,
            detects_language: model.detects_language,
            bytes: model.bytes,
            installed: model.installed,
            downloading: model.downloading,
            partial: model.partial,
            context_tokens: model.context_tokens,
            tools: model.tools,
            vision: model.vision,
            quant: model.quant,
            drafts: model.drafts,
        }
    }
}

impl From<speech::VoiceList> for VoiceList {
    fn from(list: speech::VoiceList) -> Self {
        Self {
            voices: convert_all(list.voices),
            source: match list.source {
                speech::VoiceSource::Device => VoiceSource::Device,
                speech::VoiceSource::BuiltIn => VoiceSource::BuiltIn,
                speech::VoiceSource::Company { fetched_at } => VoiceSource::Company { fetched_at },
            },
            gone: list.gone.map(Into::into),
        }
    }
}

impl From<speech::VoiceOption> for VoiceInfo {
    fn from(voice: speech::VoiceOption) -> Self {
        Self {
            id: voice.id,
            name: voice.name,
            detail: voice.detail,
            languages: voice.languages,
            origin: match voice.origin {
                speech::VoiceOrigin::Listed => VoiceOrigin::Listed,
                speech::VoiceOrigin::Own => VoiceOrigin::Own,
                speech::VoiceOrigin::Typed => VoiceOrigin::Typed,
            },
        }
    }
}

impl From<marks::SpeechMark> for SpeechMark {
    fn from(mark: marks::SpeechMark) -> Self {
        Self {
            text: mark.text,
            offset: mark.offset,
            at_ms: mark.at_ms,
            unit: match mark.unit {
                marks::MarkUnit::Sentence => MarkUnit::Sentence,
                marks::MarkUnit::Word => MarkUnit::Word,
            },
            native: mark.source == marks::MarkSource::Native,
        }
    }
}

impl From<ModelJob> for spine::ModelJob {
    fn from(job: ModelJob) -> Self {
        match job {
            ModelJob::Chat => Self::Chat,
            ModelJob::Transcribe => Self::Transcribe,
            ModelJob::Speak => Self::Speak,
            ModelJob::Image => Self::Image,
            ModelJob::Embed => Self::Embed,
        }
    }
}

impl From<ai_providers::GroupedChoices> for GroupedChoices {
    fn from(choices: ai_providers::GroupedChoices) -> Self {
        Self {
            groups: choices
                .groups
                .into_iter()
                .map(|group| ModelChoiceGroup {
                    provider: group.provider,
                    title: group.title,
                    kind: Some(group.kind.into()),
                    choices: convert_all(group.choices),
                    needs_setup: convert_all(group.needs_setup),
                })
                .collect(),
        }
    }
}

impl From<records::ModelChoice> for ModelChoice {
    fn from(choice: records::ModelChoice) -> Self {
        Self {
            value: choice.value,
            provider: choice.provider,
            model_id: choice.model_id,
            label: choice.label,
            ready: choice.ready,
            step: choice.step.map(Into::into),
            maker: choice.maker,
            logo: choice.logo,
            profile: choice.profile.map(Into::into),
            capabilities: choice.capabilities.into(),
        }
    }
}

impl From<records::SetupStep> for SetupStep {
    fn from(step: records::SetupStep) -> Self {
        use records::SetupStep as S;
        match step {
            S::AddApiKey { provider, title } => Self::AddApiKey { provider, title },
            S::Download { model, bytes } => Self::Download { model, bytes },
            S::AllowSpeechRecognition => Self::AllowSpeechRecognition,
            S::DownloadSpeechLanguage => Self::DownloadSpeechLanguage,
            S::OpenHex => Self::OpenHex,
            S::DownloadInHex => Self::DownloadInHex,
            S::Unavailable => Self::Unavailable,
        }
    }
}

impl From<roci_api::ProviderSettings> for ProviderSettings {
    fn from(settings: roci_api::ProviderSettings) -> Self {
        Self {
            providers: convert_all(settings.providers),
            servers: convert_all(settings.servers),
            server_apps: settings
                .server_apps
                .into_iter()
                .map(|app| ServerAppOption {
                    id: app.id,
                    title: app.title,
                    logo: app.logo,
                })
                .collect(),
        }
    }
}

impl From<roci_api::ProviderSetting> for ProviderSetting {
    fn from(setting: roci_api::ProviderSetting) -> Self {
        Self {
            provider: setting.provider,
            kind: setting.kind.into(),
            title: setting.title,
            logo: setting.logo,
            host: setting.host,
            server_app: setting.server_app,
            app_is_proven: setting.app_is_proven,
            saved: setting.saved,
            active: setting.active,
            api_key: setting.api_key,
            base_url: setting.base_url,
            default_base_url: setting.default_base_url,
            needs_key: setting.needs_key,
            testable: setting.testable,
            browse_url: setting.browse_url,
            keys_url: setting.keys_url,
            status: setting.status.into(),
            check: setting.check.map(Into::into),
            models: convert_all(setting.models),
        }
    }
}

impl From<sources::ProviderKind> for ProviderKind {
    fn from(kind: sources::ProviderKind) -> Self {
        match kind {
            sources::ProviderKind::Cloud => Self::Cloud,
            sources::ProviderKind::Server => Self::Server,
            sources::ProviderKind::OnDevice => Self::OnDevice,
        }
    }
}

impl From<core_providers::ProviderStatus> for ProviderStatus {
    fn from(status: core_providers::ProviderStatus) -> Self {
        use core_providers::ProviderStatus as S;
        match status {
            S::NotSetUp => Self::NotSetUp,
            S::Off => Self::Off,
            S::NeedsKey => Self::NeedsKey,
            S::NeedsBaseUrl => Self::NeedsBaseUrl,
            S::CantConnect => Self::CantConnect,
            S::On => Self::On,
        }
    }
}

impl From<core_providers::ConnectionCheck> for ConnectionCheck {
    fn from(check: core_providers::ConnectionCheck) -> Self {
        Self {
            ok: check.ok,
            at: check.at,
            models: check.models,
            failure: check.failure.map(Into::into),
        }
    }
}

impl From<core_providers::ConnectionFailure> for ConnectionFailure {
    fn from(failure: core_providers::ConnectionFailure) -> Self {
        use core_providers::ConnectionFailure as F;
        match failure {
            F::Unauthorized => Self::Unauthorized,
            F::Forbidden => Self::Forbidden,
            F::NotFound => Self::NotFound,
            F::Network { base_url } => Self::Network { base_url },
            F::Other { message } => Self::Other { message },
        }
    }
}

impl From<roci_api::ProviderModel> for ProviderModel {
    fn from(model: roci_api::ProviderModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            display_name: model.display_name,
            capabilities: model.capabilities.into(),
            corrections: convert_all(model.corrections),
        }
    }
}

impl From<ProviderChange> for core_providers::ProviderChange {
    fn from(change: ProviderChange) -> Self {
        match change {
            ProviderChange::SetActive { provider, on } => Self::SetActive { provider, on },
            ProviderChange::SetApiKey { provider, key } => Self::SetApiKey { provider, key },
            ProviderChange::SetBaseUrl { provider, url } => Self::SetBaseUrl { provider, url },
            ProviderChange::SetServerApp { provider, app } => Self::SetServerApp { provider, app },
            ProviderChange::AddModel { provider, model } => Self::AddModel { provider, model },
            ProviderChange::RemoveModel { provider, model } => Self::RemoveModel { provider, model },
            ProviderChange::RenameModel { provider, model, name } => Self::RenameModel { provider, model, name },
            ProviderChange::SetModelOverride {
                provider,
                model,
                capability,
                value,
            } => Self::SetModelOverride {
                provider,
                model,
                capability: capability.into(),
                value,
            },
            ProviderChange::SetModelPrice {
                provider,
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
            } => Self::SetModelPrice {
                provider,
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
            },
        }
    }
}

impl From<roci_api::AddServerOutcome> for AddServerOutcome {
    fn from(outcome: roci_api::AddServerOutcome) -> Self {
        use roci_api::AddServerOutcome as O;
        match outcome {
            O::Saved { provider } => Self::Saved { provider },
            O::Invalid => Self::Invalid,
            O::NeedsHttps => Self::NeedsHttps,
            O::NoAnswer { base_url } => Self::NoAnswer { base_url },
        }
    }
}

impl From<roci_api::EngineSettingsView> for EngineSettings {
    fn from(view: roci_api::EngineSettingsView) -> Self {
        Self {
            idle_minutes: view.idle_minutes,
            memory_margin_mib: view.memory_margin_mib,
            cache_ram_mib: view.cache_ram_mib,
            models_max: view.models_max,
            idle_minutes_options: view.idle_minutes_options,
            memory_margin_mib_options: view.memory_margin_mib_options,
            cache_ram_mib_options: view.cache_ram_mib_options,
            models_max_options: view.models_max_options,
            restart_pending: view.restart_pending,
        }
    }
}

impl From<EngineChange> for core_engine::EngineChange {
    fn from(change: EngineChange) -> Self {
        match change {
            EngineChange::SetIdleMinutes { minutes } => Self::SetIdleMinutes(minutes),
            EngineChange::SetMemoryMarginMib { mib } => Self::SetMemoryMarginMib(mib),
            EngineChange::SetCacheRamMib { mib } => Self::SetCacheRamMib(mib),
            EngineChange::SetModelsMax { count } => Self::SetModelsMax(count),
        }
    }
}

impl From<ProviderScan> for roci_api::ProviderScan {
    fn from(scan: ProviderScan) -> Self {
        match scan {
            ProviderScan::None => Self::None,
            ProviderScan::Saved => Self::Saved,
            ProviderScan::ThisDevice => Self::ThisDevice,
        }
    }
}

impl From<roci_core::models::catalog::Kind> for LocalModelKind {
    fn from(kind: roci_core::models::catalog::Kind) -> Self {
        use roci_core::models::catalog::Kind as K;
        match kind {
            K::Speech => Self::Speech,
            K::Voice => Self::Voice,
            K::Embedding => Self::Embedding,
            K::Reranker => Self::Reranker,
            K::Chat => Self::Chat,
        }
    }
}
