//! Portable, content-free metrics processing shared by the Tokrate desktop hosts.

mod antigravity;
mod antigravity_db;
mod antigravity_turns;
mod claude_parser;
mod delegation;
mod error_alerts;
mod error_notifications;
mod grok;
mod history;
mod kimi;
mod live;
mod model;
mod monitor;
mod opencode;
mod opencode_db;
mod opencode_turns;
mod parser;
mod private_file;
mod prompt_size;
mod protobuf;
mod provider_errors;
mod reader;
mod selector;
mod sharing;
mod sources;
mod sqlite_read;
mod t3_identity;

#[cfg(test)]
mod antigravity_tests;
#[cfg(test)]
mod error_alerts_tests;
#[cfg(test)]
mod error_notifications_tests;
#[cfg(test)]
mod kimi_tests;
#[cfg(test)]
mod opencode_tests;
#[cfg(test)]
mod outcome_tests;
#[cfg(test)]
mod provider_errors_tests;
#[cfg(test)]
mod source_profile_tests;
#[cfg(test)]
mod tests;

pub use antigravity::AntigravityMonitor;
pub use error_alerts::{
    relevant_error_alerts, CommunityErrorAlert, RelevantErrorAlert, MAX_ERROR_ALERTS,
};
pub use error_notifications::{
    ErrorNotification, ErrorNotificationKind, ErrorNotificationPlanner, MAX_NOTIFICATIONS_PER_HOUR,
    RECOVERY_WINDOW_MINUTES,
};
pub use grok::GrokMonitor;
pub use history::History;
pub use live::{
    LiveResponses, LiveScope, LiveValue, LIVE_CAPACITY, LIVE_VALUE_COUNT, LIVE_VALUE_WINDOW_MINUTES,
};
pub use model::{
    request_outcome_key, response_qualifies, ProviderBadge, ReportedReasoningEffort,
    CallTtft, RequestOutcome, RequestOutcomeKind, ResponseMetric, ToolSurface, TurnMetric,
    ANTIGRAVITY_CLIENT, ANTIGRAVITY_METRIC_VERSION, ANTIGRAVITY_PARSER_VERSION, CLAUDE_CLIENT,
    CLAUDE_METRIC_VERSION, CLAUDE_PARSER_VERSION, CLAUDE_SUBAGENT_METRIC_VERSION, CODEX_CLIENT,
    CODEX_METRIC_VERSION, CODEX_PARSER_VERSION, GROK_CLIENT, GROK_METRIC_VERSION,
    GROK_PARSER_VERSION, KIMI_CLIENT, KIMI_METRIC_VERSION, KIMI_PARSER_VERSION, OPENCODE_CLIENT,
    OPENCODE_METRIC_VERSION, OPENCODE_PARSER_VERSION, REQUEST_OUTCOME_METRIC_VERSION,
    RESPONSE_MAX_DURATION_SECONDS, RESPONSE_METRIC_VERSION, RESPONSE_MIN_OUTPUT_TOKENS,
    T3_CODE_CLIENT,
};
pub use monitor::{Monitor, SourceChange, SourceFileCheckpoint};
pub use opencode::OpenCodeMonitor;
pub use private_file::{read_private_file, write_private_file, MAX_SMALL_FILE_BYTES};
pub use prompt_size::{
    validate_prompt_size_buckets, PromptSizeBucket, PromptSizeTracker, MAX_PROMPT_SIZE_BIN_TOKENS,
    MAX_PROMPT_SIZE_REQUESTS, PROMPT_SIZE_BUCKETS,
};
pub use provider_errors::{
    LocalProviderErrors, ProviderErrorGroup, ProviderErrorKind, LOCAL_ERROR_WINDOW_HOURS,
    MAX_LOCAL_ERROR_GROUPS,
};
pub use selector::{
    fallback_model, tray_reading, AutoSelector, ModelKey, SelectionMode, TrayReading,
    TrayReadingKind, AUTO_LEAD_SECONDS, AUTO_WINDOW_MINUTES,
};
pub use sharing::{
    example_request_json, signed_request, SharedRequestCount, SharedSample, SharedSampleEnvelope,
    SharingQueue, SignedRequest, UploadBatch, APP_VERSION, MAX_PENDING_REQUEST_COUNTS,
    MAX_PENDING_SAMPLES,
};
pub use sources::{SourceCheckpoints, SourceMonitor, WatchFolder};

/// Errors produced while validating or encoding a public sharing request.
#[derive(Debug)]
pub enum CoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    InvalidRequest(&'static str),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Json(error) => write!(f, "JSON error: {error}"),
            Self::InvalidRequest(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::InvalidRequest(_) => None,
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
