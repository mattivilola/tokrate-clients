use crate::model::{
    bedrock_region_or_unknown, consistent_prompt_cache, ReportedReasoningEffort, RequestOutcome,
    RequestOutcomeKind, ToolSurface, TurnMetric, ANTIGRAVITY_CLIENT, ANTIGRAVITY_METRIC_VERSION,
    ANTIGRAVITY_PARSER_VERSION, CLAUDE_CLIENT, CLAUDE_METRIC_VERSION, CLAUDE_PARSER_VERSION,
    CLAUDE_SUBAGENT_METRIC_VERSION, CODEX_CLIENT, CODEX_METRIC_VERSION, CODEX_PARSER_VERSION,
    GROK_CLIENT, GROK_METRIC_VERSION, GROK_PARSER_VERSION, KIMI_CLIENT, KIMI_METRIC_VERSION,
    KIMI_PARSER_VERSION, OPENCODE_CLIENT, OPENCODE_METRIC_VERSION, OPENCODE_PARSER_VERSION,
    REQUEST_OUTCOME_METRIC_VERSION, T3_CODE_CLIENT,
};
use crate::prompt_size::{validate_prompt_size_buckets, PromptSizeBucket};
use crate::CoreError;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use ed25519_dalek::{Signer, SigningKey};
use rand::{rngs::OsRng, Rng};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use uuid::Uuid;

pub const APP_VERSION: &str = "0.1.35";
pub const MAX_PENDING_SAMPLES: usize = 1_000;
/// The request-count entries wait in a queue of their own with the same cap.
pub const MAX_PENDING_REQUEST_COUNTS: usize = 1_000;
const MAX_BATCH_SAMPLES: usize = 50;
const MAX_BATCH_REQUEST_COUNTS: usize = 50;
/// A request-count entry carries at most this many of each count; a larger total is split.
const MAX_COUNT_PER_ENTRY: u64 = 10_000;
/// The envelope version of an upload (contract "Request outcomes (0.1.22)").
const ENVELOPE_SCHEMA_VERSION: u8 = 2;
/// Outcomes already counted are remembered up to this many, oldest first out.
const MAX_SEEN_OUTCOMES: usize = 50_000;
const MAX_REQUEST_BYTES: usize = 65_536;
const QUEUE_RETENTION_SECONDS: i64 = 24 * 60 * 60;
/// Samples are timed to this period (`observedAt` is floored to it), and uploads leave at the
/// boundaries between periods.
const OBSERVED_PERIOD_SECONDS: i64 = 300;
/// Additional random delay after the one-minute grace period; all records in one slot share it.
const MAX_UPLOAD_JITTER_MS: i64 = 60_000;
const MAX_SEEN_LOCAL_IDS: usize = 50_000;
/// The upper bound the service accepts for delegated subagent output of one turn.
const MAX_DELEGATED_OUTPUT_TOKENS: i64 = 100_000_000;

/// A strictly allowlisted telemetry row. The local metric pseudonym is never included.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedSample {
    pub sample_id: Uuid,
    pub observed_at: String,
    pub client: String,
    pub client_version: String,
    pub app_version: &'static str,
    pub parser_version: String,
    pub metric_version: String,
    pub model: String,
    pub provider: String,
    pub reasoning_effort: String,
    pub source_kind: String,
    pub output_tokens: i64,
    pub reasoning_output_tokens: Option<i64>,
    pub duration_ms: f64,
    pub ttft_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_ttft: Option<crate::model::CallTtft>,
    /// Output tokens of the turn's qualifying API responses (always serialized, null if none).
    pub response_output_tokens: Option<i64>,
    pub response_duration_ms: Option<f64>,
    pub response_count: Option<i64>,
    /// Amazon Bedrock inference-profile region (`us`, `eu`, ... or `unknown`); null otherwise.
    pub provider_region: Option<String>,
    /// Output tokens of subagent work the turn started (always serialized): a number for
    /// primary turns, null for every other source kind.
    pub delegated_output_tokens: Option<i64>,
    /// Where the coding tool ran, as a category (always serialized, null when unknown).
    pub surface: Option<ToolSurface>,
    /// Prompt-cache usage (always serialized, null when the source does not report it): input
    /// tokens of the turn including cached ones, those read from the cache, and those written to
    /// it (Claude Code only).
    pub input_tokens: Option<i64>,
    pub cache_read_input_tokens: Option<i64>,
    pub cache_write_input_tokens: Option<i64>,
    pub prompt_size_buckets: Option<Vec<PromptSizeBucket>>,
}

impl SharedSample {
    pub fn from_metric(metric: &TurnMetric, sample_id: Uuid) -> Option<Self> {
        let (client, parser_version, metric_version) = match (
            metric.client.as_str(),
            metric.parser_version.as_str(),
            metric.metric_version.as_str(),
        ) {
            (CODEX_CLIENT, CODEX_PARSER_VERSION, CODEX_METRIC_VERSION) => {
                (CODEX_CLIENT, CODEX_PARSER_VERSION, CODEX_METRIC_VERSION)
            }
            (CLAUDE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_METRIC_VERSION) => {
                (CLAUDE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_METRIC_VERSION)
            }
            (CLAUDE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_SUBAGENT_METRIC_VERSION) => (
                CLAUDE_CLIENT,
                CLAUDE_PARSER_VERSION,
                CLAUDE_SUBAGENT_METRIC_VERSION,
            ),
            (GROK_CLIENT, GROK_PARSER_VERSION, GROK_METRIC_VERSION) => {
                (GROK_CLIENT, GROK_PARSER_VERSION, GROK_METRIC_VERSION)
            }
            (ANTIGRAVITY_CLIENT, ANTIGRAVITY_PARSER_VERSION, ANTIGRAVITY_METRIC_VERSION) => (
                ANTIGRAVITY_CLIENT,
                ANTIGRAVITY_PARSER_VERSION,
                ANTIGRAVITY_METRIC_VERSION,
            ),
            (OPENCODE_CLIENT, OPENCODE_PARSER_VERSION, OPENCODE_METRIC_VERSION) => (
                OPENCODE_CLIENT,
                OPENCODE_PARSER_VERSION,
                OPENCODE_METRIC_VERSION,
            ),
            (KIMI_CLIENT, KIMI_PARSER_VERSION, KIMI_METRIC_VERSION) => {
                (KIMI_CLIENT, KIMI_PARSER_VERSION, KIMI_METRIC_VERSION)
            }
            (T3_CODE_CLIENT, CODEX_PARSER_VERSION, CODEX_METRIC_VERSION) => {
                (T3_CODE_CLIENT, CODEX_PARSER_VERSION, CODEX_METRIC_VERSION)
            }
            (T3_CODE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_METRIC_VERSION) => {
                (T3_CODE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_METRIC_VERSION)
            }
            (T3_CODE_CLIENT, CLAUDE_PARSER_VERSION, CLAUDE_SUBAGENT_METRIC_VERSION) => (
                T3_CODE_CLIENT,
                CLAUDE_PARSER_VERSION,
                CLAUDE_SUBAGENT_METRIC_VERSION,
            ),
            (T3_CODE_CLIENT, ANTIGRAVITY_PARSER_VERSION, ANTIGRAVITY_METRIC_VERSION) => (
                T3_CODE_CLIENT,
                ANTIGRAVITY_PARSER_VERSION,
                ANTIGRAVITY_METRIC_VERSION,
            ),
            _ => return None,
        };
        // Kimi Code attributes Moonshot's own API or nothing, and reports no cache writes.
        if client == KIMI_CLIENT
            && (!matches!(
                metric.provider.as_deref(),
                None | Some("moonshot" | "unknown")
            ) || metric.cache_write_input_tokens.is_some())
        {
            return None;
        }
        // OpenCode keeps the raw provider id (a gateway, a vendor plan, a local server) locally;
        // only the providers of the public allowlist, or none, may leave the device.
        if client == OPENCODE_CLIENT
            && !matches!(
                metric.provider.as_deref(),
                None | Some("anthropic" | "openai" | "google" | "xai" | "unknown")
            )
        {
            return None;
        }
        let duration_ms = metric.duration_seconds * 1_000.0;
        if !duration_ms.is_finite()
            || !(1.0..=86_400_000.0).contains(&duration_ms)
            || !(0..=10_000_000).contains(&metric.output_tokens)
            || !metric.turn_speed_is_plausible()
        {
            return None;
        }
        // A primary turn is shared once its delegated output is final; other kinds carry null.
        let source_kind = match metric.source_kind.as_deref() {
            Some("primary") => "primary",
            Some("subagent") => "subagent",
            _ => "unknown",
        };
        let delegated_output_tokens = if source_kind == "primary" {
            Some(
                metric
                    .delegated_output_tokens
                    .filter(|value| (0..=MAX_DELEGATED_OUTPUT_TOKENS).contains(value))?,
            )
        } else {
            None
        };
        let observed_bucket = metric.completed_at.timestamp().div_euclid(300) * 300;
        let observed_at = DateTime::<Utc>::from_timestamp(observed_bucket, 0)?;
        let reasoning_output_tokens = metric
            .reasoning_output_tokens
            .filter(|value| (0..=metric.output_tokens).contains(value));
        let ttft_ms = metric.ttft_seconds().and_then(|value| {
            let milliseconds = value * 1_000.0;
            (milliseconds.is_finite() && (0.0..=duration_ms).contains(&milliseconds))
                .then_some(milliseconds)
        });
        let (response_output_tokens, response_duration_ms, response_count) =
            shared_response_fields(metric);
        let provider = shared_provider(
            client,
            parser_version,
            metric_version,
            metric.provider.as_deref(),
        );
        let cache = consistent_prompt_cache(
            metric.input_tokens,
            metric.cache_read_input_tokens,
            metric.cache_write_input_tokens,
        );
        let (input_tokens, cache_read_input_tokens, cache_write_input_tokens) = if client
            == T3_CODE_CLIENT
            && parser_version != CLAUDE_PARSER_VERSION
            && metric.cache_write_input_tokens.is_some()
        {
            return None;
        } else {
            cache
        };
        let model = metric
            .model
            .as_deref()
            .filter(|value| safe_identifier(value, 80, false))
            .unwrap_or("unknown");
        Some(Self {
            sample_id,
            observed_at: format_date(observed_at),
            client: client.to_owned(),
            client_version: metric
                .client_version
                .as_deref()
                .filter(|value| safe_identifier(value, 40, true))
                .unwrap_or("unknown")
                .to_owned(),
            app_version: APP_VERSION,
            parser_version: parser_version.to_owned(),
            metric_version: metric_version.to_owned(),
            model: model.to_owned(),
            provider: provider.to_owned(),
            reasoning_effort: metric
                .reasoning_effort
                .as_deref()
                .filter(|value| ReportedReasoningEffort::is_allowed(value))
                .unwrap_or("unknown")
                .to_owned(),
            source_kind: source_kind.to_owned(),
            output_tokens: metric.output_tokens,
            reasoning_output_tokens,
            duration_ms,
            ttft_ms,
            call_ttft: if model != "unknown"
                && matches!(
                    (client, parser_version, metric_version),
                    (
                        ANTIGRAVITY_CLIENT,
                        ANTIGRAVITY_PARSER_VERSION,
                        ANTIGRAVITY_METRIC_VERSION
                    ) | (
                        T3_CODE_CLIENT,
                        ANTIGRAVITY_PARSER_VERSION,
                        ANTIGRAVITY_METRIC_VERSION
                    )
                ) {
                metric.call_ttft.clone()
            } else {
                None
            },
            response_output_tokens,
            response_duration_ms,
            response_count,
            provider_region: (provider == "amazon-bedrock")
                .then(|| bedrock_region_or_unknown(metric.provider_region.as_deref()).to_owned()),
            delegated_output_tokens,
            surface: metric.surface,
            input_tokens,
            cache_read_input_tokens,
            cache_write_input_tokens,
            prompt_size_buckets: (client != GROK_CLIENT)
                .then(|| metric.prompt_size_buckets.clone())
                .flatten()
                .filter(|buckets| {
                    validate_prompt_size_buckets(buckets)
                        == input_tokens.zip(cache_read_input_tokens)
                        && buckets
                            .iter()
                            .map(|bucket| u64::from(bucket.request_count))
                            .sum::<u64>()
                            >= response_count.map(|count| count.max(0) as u64).unwrap_or(0)
                }),
        })
    }
}

/// The response fields travel together or not at all: any inconsistency with the turn drops them.
fn shared_response_fields(metric: &TurnMetric) -> (Option<i64>, Option<f64>, Option<i64>) {
    match metric.plausible_response_timing() {
        Some((tokens, seconds, count)) => (Some(tokens), Some(seconds * 1_000.0), Some(count)),
        None => (None, None, None),
    }
}

/// Providers the public allowlist accepts. Bedrock and Vertex routes are attributed only for
/// Claude Code, Google only for Antigravity and OpenCode, and Moonshot only for Kimi Code; any
/// other value or pairing is shared as `unknown`.
fn shared_provider(
    client: &str,
    parser_version: &str,
    metric_version: &str,
    provider: Option<&str>,
) -> &'static str {
    if client == T3_CODE_CLIENT {
        return match (parser_version, metric_version, provider) {
            (CODEX_PARSER_VERSION, CODEX_METRIC_VERSION, Some("openai")) => "openai",
            (
                CLAUDE_PARSER_VERSION,
                CLAUDE_METRIC_VERSION | CLAUDE_SUBAGENT_METRIC_VERSION,
                Some("anthropic"),
            ) => "anthropic",
            (
                CLAUDE_PARSER_VERSION,
                CLAUDE_METRIC_VERSION | CLAUDE_SUBAGENT_METRIC_VERSION,
                Some("amazon-bedrock"),
            ) => "amazon-bedrock",
            (
                CLAUDE_PARSER_VERSION,
                CLAUDE_METRIC_VERSION | CLAUDE_SUBAGENT_METRIC_VERSION,
                Some("google-vertex"),
            ) => "google-vertex",
            (ANTIGRAVITY_PARSER_VERSION, ANTIGRAVITY_METRIC_VERSION, Some("google")) => "google",
            _ => "unknown",
        };
    }
    match (client, provider) {
        (_, Some("openai")) => "openai",
        (_, Some("anthropic")) => "anthropic",
        (_, Some("xai")) => "xai",
        (ANTIGRAVITY_CLIENT | OPENCODE_CLIENT, Some("google")) => "google",
        (KIMI_CLIENT, Some("moonshot")) => "moonshot",
        (CLAUDE_CLIENT, Some("amazon-bedrock")) => "amazon-bedrock",
        (CLAUDE_CLIENT, Some("google-vertex")) => "google-vertex",
        _ => "unknown",
    }
}

/// Signed upload body returned to the host; credentials never enter local history or the queue.
#[derive(Clone, Debug, PartialEq)]
pub struct SignedRequest {
    pub body: Vec<u8>,
    pub public_key: String,
    pub signature: String,
}

/// Builds the exact JSON bytes that the host sends and signs them with the installation key. Both
/// lists are always in the body (an empty array when there is nothing); at least one item is
/// needed in all.
pub fn signed_request(
    samples: &[SharedSample],
    request_counts: &[SharedRequestCount],
    private_key: &[u8; 32],
    now: DateTime<Utc>,
) -> Result<SignedRequest, CoreError> {
    if samples.len() > MAX_BATCH_SAMPLES
        || request_counts.len() > MAX_BATCH_REQUEST_COUNTS
        || samples.is_empty() && request_counts.is_empty()
    {
        return Err(CoreError::InvalidRequest(
            "a request must contain up to 50 samples and up to 50 request counts, and at least one item",
        ));
    }
    let body = serde_json::to_vec(&envelope_value(samples, request_counts, now)?)?;
    if body.len() > MAX_REQUEST_BYTES {
        return Err(CoreError::InvalidRequest(
            "the signed request exceeds 65,536 bytes",
        ));
    }
    let signing_key = SigningKey::from_bytes(private_key);
    let signature = signing_key.sign(&body);
    Ok(SignedRequest {
        body,
        public_key: BASE64.encode(signing_key.verifying_key().to_bytes()),
        signature: BASE64.encode(signature.to_bytes()),
    })
}

/// The envelope as the JSON value that is sent: the one place it is built, so the body of a
/// request and the consent example cannot differ.
fn envelope_value(
    samples: &[SharedSample],
    request_counts: &[SharedRequestCount],
    now: DateTime<Utc>,
) -> Result<Value, CoreError> {
    Ok(serde_json::to_value(SharedSampleEnvelope {
        schema_version: ENVELOPE_SCHEMA_VERSION,
        sent_at: format_date(now),
        samples: samples.to_vec(),
        request_counts: request_counts.to_vec(),
    })?)
}

/// The "See exactly what is sent" example: obviously fake values (nothing here comes from the
/// user's history) run through the real allowlist and the real envelope, pretty-printed. The
/// fields therefore cannot drift from what a request carries.
pub fn example_request_json() -> String {
    let mut metric = TurnMetric::new(
        "example-local-id-never-uploaded".to_owned(),
        DateTime::<Utc>::from_timestamp(1_767_268_980, 0).expect("a valid example time"),
        Some("example-model".to_owned()),
        1_234,
        20.0,
        Some(0.84),
        61.7,
        None,
        Some("1.2.3".to_owned()),
        Some(400),
        Some("primary".to_owned()),
        Some("openai".to_owned()),
        Some("medium".to_owned()),
    );
    metric.response_output_tokens = Some(1_000);
    metric.response_duration_seconds = Some(12.5);
    metric.response_count = Some(3);
    metric.delegated_output_tokens = Some(0);
    metric.surface = Some(ToolSurface::Cli);
    metric.set_prompt_cache(Some(48_000), Some(36_000), None);
    metric.prompt_size_buckets = Some(vec![PromptSizeBucket {
        bucket: "8k-32k".to_owned(),
        request_count: 3,
        input_tokens: 48_000,
        cache_read_input_tokens: 36_000,
    }]);
    let sample = SharedSample::from_metric(
        &metric,
        Uuid::parse_str("00000000-0000-4000-8000-000000000000").expect("a valid example id"),
    )
    .expect("the example metric is shareable");
    // One request-count entry, built by the same validation and splitting as a real one.
    let outcome = RequestOutcome::new(
        "example-local-key-never-uploaded".to_owned(),
        DateTime::<Utc>::from_timestamp(1_767_268_980, 0).expect("a valid example time"),
        CODEX_CLIENT,
        Some("1.2.3".to_owned()),
        CODEX_PARSER_VERSION,
        Some("example-model"),
        Some("openai"),
        RequestOutcomeKind::Succeeded,
    )
    .expect("the example outcome is known");
    let counts = OpenCount {
        succeeded: 41,
        overloaded: 3,
        server_error: 0,
        throttled: 1,
        blocked: 1,
        ..OpenCount::default()
    };
    let request_counts = CountKey::of(&outcome)
        .expect("the example outcome is shareable")
        .entries(&counts, || {
            Uuid::parse_str("00000000-0000-4000-8000-000000000001").expect("a valid example id")
        });
    let sent_at = DateTime::<Utc>::from_timestamp(1_767_269_100, 0).expect("a valid example time");
    let envelope =
        envelope_value(&[sample], &request_counts, sent_at).expect("the example envelope encodes");
    serde_json::to_string_pretty(&envelope).expect("a JSON value prints")
}

/// Draws the delay after an upload slot's boundary at which that slot's samples leave.
type JitterSource = Box<dyn FnMut() -> Duration + Send>;

/// Memory-only queue for post-consent turns. No key material or account identity is stored here.
/// Uploads use five-minute slots, with one shared random delay of up to a minute and an additional
/// one-minute grace after each slot. A sample's slot is
/// `max(bucket + 300, ceil((queuedAt - 60) / 300) * 300)`, so normally settled turns leave shortly
/// after their bucket closes and late turns map to shifted five-minute windows.
///
/// Request outcomes are counted per five-minute bucket and enter their own queue of request-count
/// entries one minute after the bucket closes; see [`SharingQueue::enqueue_outcomes`].
pub struct SharingQueue {
    enabled_since: Option<DateTime<Utc>>,
    pending: VecDeque<PendingSample>,
    seen_local_ids: HashSet<String>,
    /// Outcome counts by bucket and model that have not been queued yet.
    open_counts: HashMap<CountKey, OpenCount>,
    pending_counts: VecDeque<PendingCount>,
    seen_outcomes: HashSet<String>,
    seen_outcome_order: VecDeque<String>,
    /// The delay drawn for each slot, retained for up to 24 hours after the slot even after ack.
    jitters: HashMap<i64, Duration>,
    jitter_source: JitterSource,
    /// The most samples the queue ever held at once.
    #[cfg(test)]
    peak_len: usize,
}

impl Default for SharingQueue {
    fn default() -> Self {
        Self::new()
    }
}

struct PendingSample {
    local_id: String,
    sample: SharedSample,
    /// The upload slot (boundary, in seconds since the epoch) the sample was given when queued.
    slot: i64,
}

impl SharingQueue {
    /// A queue whose delays come from the operating system's entropy.
    pub fn new() -> Self {
        Self::with_jitter_source(|| {
            Duration::milliseconds(OsRng.gen_range(0..MAX_UPLOAD_JITTER_MS))
        })
    }

    /// A queue with its own delay source (tests); every delay is held to 0 to 60 s.
    pub fn with_jitter_source(mut source: impl FnMut() -> Duration + Send + 'static) -> Self {
        Self {
            enabled_since: None,
            pending: VecDeque::new(),
            seen_local_ids: HashSet::new(),
            open_counts: HashMap::new(),
            pending_counts: VecDeque::new(),
            seen_outcomes: HashSet::new(),
            seen_outcome_order: VecDeque::new(),
            jitters: HashMap::new(),
            #[cfg(test)]
            peak_len: 0,
            jitter_source: Box::new(move || {
                source().clamp(
                    Duration::zero(),
                    Duration::milliseconds(MAX_UPLOAD_JITTER_MS),
                )
            }),
        }
    }

    pub fn enable(&mut self, now: DateTime<Utc>) {
        if self.enabled_since.is_none() {
            self.enabled_since = Some(now);
        }
    }

    /// Disabling clears pending and deduplication state immediately, request counts included.
    pub fn disable(&mut self) {
        self.enabled_since = None;
        self.pending.clear();
        self.seen_local_ids.clear();
        self.open_counts.clear();
        self.pending_counts.clear();
        self.seen_outcomes.clear();
        self.seen_outcome_order.clear();
        self.jitters.clear();
    }

    pub fn enqueue(&mut self, metrics: &[TurnMetric], now: DateTime<Utc>) {
        let Some(enabled_since) = self.enabled_since else {
            return;
        };
        self.prune(now);
        for metric in metrics {
            if metric.completed_at < enabled_since
                || metric.completed_at > now
                || self.seen_local_ids.contains(&metric.id)
                // A primary turn is re-emitted once its delegated output is final; sharing it
                // earlier would send an incomplete turn, and marking it seen would drop the
                // final version.
                || metric.source_kind.as_deref() == Some("primary")
                    && metric.delegated_output_tokens.is_none()
            {
                continue;
            }
            let Some(sample) = SharedSample::from_metric(metric, Uuid::new_v4()) else {
                continue;
            };
            let Some(slot) = upload_slot(&sample, now) else {
                continue;
            };
            self.seen_local_ids.insert(metric.id.clone());
            let source = &mut self.jitter_source;
            self.jitters.entry(slot).or_insert_with(|| source());
            // The oldest go as the newest arrive, so the queue never holds more than the cap.
            if self.pending.len() >= MAX_PENDING_SAMPLES {
                self.pending.pop_front();
            }
            self.pending.push_back(PendingSample {
                local_id: metric.id.clone(),
                sample,
                slot,
            });
            #[cfg(test)]
            {
                self.peak_len = self.peak_len.max(self.pending.len());
            }
        }
        self.forget_unused_jitters(now);
        if self.seen_local_ids.len() > MAX_SEEN_LOCAL_IDS {
            self.seen_local_ids = self
                .pending
                .iter()
                .map(|pending| pending.local_id.clone())
                .collect();
        }
    }

    /// When something queued for `slot` may leave: one minute after the slot plus its delay.
    fn slot_eligible_at(&self, slot: i64) -> DateTime<Utc> {
        let jitter = self
            .jitters
            .get(&slot)
            .copied()
            .unwrap_or_else(Duration::zero);
        DateTime::<Utc>::from_timestamp(slot, 0).unwrap_or(DateTime::<Utc>::MAX_UTC)
            + Duration::seconds(60)
            + jitter
    }

    /// When a pending sample may leave.
    fn eligible_at(&self, pending: &PendingSample) -> DateTime<Utc> {
        self.slot_eligible_at(pending.slot)
    }

    /// Returns up to 50 pending samples whose slot has come and whose delay has passed, in the
    /// order they were queued. The ones of one slot become eligible together, so they leave in
    /// one request (more than 50 take the next). Unacknowledged samples keep their UUID
    /// for retries.
    pub fn batch(&mut self, now: DateTime<Utc>) -> Vec<SharedSample> {
        self.prune(now);
        self.pending
            .iter()
            .filter(|pending| self.eligible_at(pending) <= now)
            .take(MAX_BATCH_SAMPLES)
            .map(|pending| pending.sample.clone())
            .collect()
    }

    pub fn ack(&mut self, sample_ids: &[Uuid]) {
        let acknowledged: HashSet<Uuid> = sample_ids.iter().copied().collect();
        self.pending
            .retain(|pending| !acknowledged.contains(&pending.sample.sample_id));
    }

    /// What one upload carries at `now`: the eligible samples (up to 50) and the eligible
    /// request-count entries (up to 50), together, in the order they were queued, and no more than
    /// fit in 65,536 bytes (entries make room for samples first). Counts of buckets that came
    /// due are queued first. Nothing leaves before its slot's delay is over; unacknowledged items
    /// keep their UUIDs for retries.
    pub fn upload_batch(&mut self, now: DateTime<Utc>) -> UploadBatch {
        self.settle(now);
        let mut batch = UploadBatch {
            samples: self.batch(now),
            request_counts: self
                .pending_counts
                .iter()
                .filter(|pending| self.slot_eligible_at(pending.slot) <= now)
                .take(MAX_BATCH_REQUEST_COUNTS)
                .map(|pending| pending.entry.clone())
                .collect(),
        };
        batch.fit_request_size(now);
        batch
    }

    /// Removes what the server accepted or refused for good.
    pub fn ack_batch(&mut self, batch: &UploadBatch) {
        let sample_ids: Vec<Uuid> = batch
            .samples
            .iter()
            .map(|sample| sample.sample_id)
            .collect();
        self.ack(&sample_ids);
        let acknowledged: HashSet<Uuid> = batch
            .request_counts
            .iter()
            .map(|entry| entry.count_id)
            .collect();
        self.pending_counts
            .retain(|pending| !acknowledged.contains(&pending.entry.count_id));
    }

    /// The earliest moment after `now` at which something waiting becomes eligible, or a bucket of
    /// request outcomes comes due; `None` when nothing waits. Items eligible already are not
    /// counted: a batch takes them.
    pub fn next_eligible_after(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let samples = self.pending.iter().map(|pending| self.eligible_at(pending));
        let entries = self
            .pending_counts
            .iter()
            .map(|pending| self.slot_eligible_at(pending.slot));
        let buckets = self
            .open_counts
            .values()
            .filter_map(|open| DateTime::<Utc>::from_timestamp(open.flush_at, 0));
        samples
            .chain(entries)
            .chain(buckets)
            .filter(|at| *at > now)
            .min()
    }

    /// Counts request outcomes. An outcome is taken only while sharing is on, when it happened at
    /// or after the start of the current consent, not in the future and not over 24 hours ago,
    /// and when its model, version and provider are shareable for its client; the same outcome
    /// (by its key) is counted once however often it is read. Outcomes are summed per
    /// (five-minute bucket of their time, client, client version, parser version, model,
    /// provider). A bucket's sums become one queued entry one minute after the selected sample
    /// slot; outcomes first read after that flush start the next shifted sample slot.
    pub fn enqueue_outcomes(&mut self, outcomes: &[RequestOutcome], now: DateTime<Utc>) {
        let Some(enabled_since) = self.enabled_since else {
            return;
        };
        self.settle(now);
        for outcome in outcomes {
            if outcome.occurred_at < enabled_since
                || outcome.occurred_at > now
                || now.timestamp() - outcome.occurred_at.timestamp() > QUEUE_RETENTION_SECONDS
                || self.seen_outcomes.contains(&outcome.dedupe_key)
            {
                continue;
            }
            let Some(key) = CountKey::of(outcome) else {
                continue;
            };
            self.remember_outcome(outcome.dedupe_key.clone());
            // Keep outcomes in the same shifted sample slot. Open groups stay together until
            // that slot's one-minute grace has elapsed, including when discovered late.
            let flush_at = slot_after(key.bucket, now) + 60;
            let open = self.open_counts.entry(key).or_insert_with(|| OpenCount {
                flush_at,
                ..OpenCount::default()
            });
            match outcome.kind {
                RequestOutcomeKind::Succeeded => open.succeeded += 1,
                RequestOutcomeKind::Overloaded => open.overloaded += 1,
                RequestOutcomeKind::ServerError => open.server_error += 1,
                RequestOutcomeKind::Throttled => open.throttled += 1,
                RequestOutcomeKind::Blocked => open.blocked += 1,
            }
        }
    }

    fn remember_outcome(&mut self, key: String) {
        if self.seen_outcomes.insert(key.clone()) {
            self.seen_outcome_order.push_back(key);
            while self.seen_outcome_order.len() > MAX_SEEN_OUTCOMES {
                if let Some(oldest) = self.seen_outcome_order.pop_front() {
                    self.seen_outcomes.remove(&oldest);
                }
            }
        }
    }

    /// Queues the entries of every bucket that came due by `now`.
    fn settle(&mut self, now: DateTime<Utc>) {
        if self.open_counts.is_empty() {
            return;
        }
        let mut due: Vec<CountKey> = self
            .open_counts
            .iter()
            .filter(|(_, open)| open.flush_at <= now.timestamp())
            .map(|(key, _)| key.clone())
            .collect();
        due.sort();
        for key in due {
            let Some(open) = self.open_counts.remove(&key) else {
                continue;
            };
            if now.timestamp() - key.bucket > QUEUE_RETENTION_SECONDS {
                continue;
            }
            // The due time is one minute after the selected slot. Preserve that slot directly,
            // rather than deriving it from when the host happened to look.
            let slot = open.flush_at - 60;
            let source = &mut self.jitter_source;
            self.jitters.entry(slot).or_insert_with(|| source());
            for entry in key.entries(&open, Uuid::new_v4) {
                // The oldest go as the newest arrive, like the samples.
                if self.pending_counts.len() >= MAX_PENDING_REQUEST_COUNTS {
                    self.pending_counts.pop_front();
                }
                self.pending_counts.push_back(PendingCount { entry, slot });
            }
        }
        self.forget_unused_jitters(now);
    }

    /// Request-count entries waiting to be uploaded.
    pub fn request_count_len(&self) -> usize {
        self.pending_counts.len()
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// The most samples the queue ever held at once.
    #[cfg(test)]
    pub(crate) fn peak_len(&self) -> usize {
        self.peak_len
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    fn prune(&mut self, now: DateTime<Utc>) {
        let fresh = |observed_at: &str| {
            DateTime::parse_from_rfc3339(observed_at).is_ok_and(|observed_at| {
                now.timestamp() - observed_at.timestamp() <= QUEUE_RETENTION_SECONDS
            })
        };
        self.pending
            .retain(|pending| fresh(&pending.sample.observed_at));
        self.pending_counts
            .retain(|pending| fresh(&pending.entry.observed_at));
        self.forget_unused_jitters(now);
    }

    fn forget_unused_jitters(&mut self, now: DateTime<Utc>) {
        let now = now.timestamp();
        self.jitters.retain(|slot, _| {
            let age = now - *slot;
            (-OBSERVED_PERIOD_SECONDS..=QUEUE_RETENTION_SECONDS).contains(&age)
        });
    }
}

/// One request-count entry waiting for its upload slot.
struct PendingCount {
    entry: SharedRequestCount,
    slot: i64,
}

/// What the entries of one (bucket, client, version, model, provider) have counted so far, and
/// when they are queued.
#[derive(Default)]
struct OpenCount {
    /// Seconds since the epoch at which the entry is queued.
    flush_at: i64,
    succeeded: u64,
    overloaded: u64,
    server_error: u64,
    throttled: u64,
    blocked: u64,
}

/// What request counts are summed by. Everything in it is already validated and shareable.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct CountKey {
    /// Start of the five-minute bucket, in seconds since the epoch.
    bucket: i64,
    client: &'static str,
    client_version: String,
    parser_version: &'static str,
    model: String,
    provider: &'static str,
}

impl CountKey {
    /// The key of an outcome, or `None` when it may not be shared: an unknown client or parser
    /// version, a model that does not match the public pattern (an `unknown` model is never
    /// sent), or a provider the client's allowlist lacks.
    fn of(outcome: &RequestOutcome) -> Option<Self> {
        let (client, parser_version) = match (outcome.client, outcome.parser_version) {
            (CLAUDE_CLIENT, CLAUDE_PARSER_VERSION) => (CLAUDE_CLIENT, CLAUDE_PARSER_VERSION),
            (CODEX_CLIENT, CODEX_PARSER_VERSION) => (CODEX_CLIENT, CODEX_PARSER_VERSION),
            (T3_CODE_CLIENT, CODEX_PARSER_VERSION) => (T3_CODE_CLIENT, CODEX_PARSER_VERSION),
            (T3_CODE_CLIENT, CLAUDE_PARSER_VERSION) => (T3_CODE_CLIENT, CLAUDE_PARSER_VERSION),
            (OPENCODE_CLIENT, OPENCODE_PARSER_VERSION) => {
                (OPENCODE_CLIENT, OPENCODE_PARSER_VERSION)
            }
            (KIMI_CLIENT, KIMI_PARSER_VERSION) => (KIMI_CLIENT, KIMI_PARSER_VERSION),
            _ => return None,
        };
        let model = Some(outcome.model.as_str())
            .filter(|model| *model != "unknown" && safe_identifier(model, 80, false))?;
        Some(Self {
            bucket: outcome
                .occurred_at
                .timestamp()
                .div_euclid(OBSERVED_PERIOD_SECONDS)
                * OBSERVED_PERIOD_SECONDS,
            client,
            client_version: outcome
                .client_version
                .as_deref()
                .filter(|value| safe_identifier(value, 40, true))
                .unwrap_or("unknown")
                .to_owned(),
            parser_version,
            model: model.to_owned(),
            provider: request_count_provider(client, parser_version, &outcome.provider)?,
        })
    }

    /// The entries these counts make: one, or more when a count passes 10,000, each with a fresh
    /// id from `new_id` and a sum of at least one. Nothing for counts that are all zero.
    fn entries(
        &self,
        counts: &OpenCount,
        mut new_id: impl FnMut() -> Uuid,
    ) -> Vec<SharedRequestCount> {
        let observed_at = DateTime::<Utc>::from_timestamp(self.bucket, 0)
            .map(format_date)
            .unwrap_or_default();
        let mut remaining = [
            counts.succeeded,
            counts.overloaded,
            counts.server_error,
            counts.throttled,
            counts.blocked,
        ];
        let mut entries = Vec::new();
        while remaining.iter().any(|count| *count > 0) {
            let take = remaining.map(|count| count.min(MAX_COUNT_PER_ENTRY));
            for (left, taken) in remaining.iter_mut().zip(take) {
                *left -= taken;
            }
            entries.push(SharedRequestCount {
                count_id: new_id(),
                observed_at: observed_at.clone(),
                client: self.client.to_owned(),
                client_version: self.client_version.clone(),
                app_version: APP_VERSION,
                parser_version: self.parser_version.to_owned(),
                metric_version: REQUEST_OUTCOME_METRIC_VERSION.to_owned(),
                model: self.model.clone(),
                provider: self.provider.to_owned(),
                succeeded: take[0] as u32,
                overloaded: take[1] as u32,
                server_error: take[2] as u32,
                throttled: take[3] as u32,
                blocked: take[4] as u32,
            });
        }
        entries
    }
}

/// The providers a client's request counts may name (contract "Request outcomes (0.1.22)"). Not
/// `unknown`, and nothing the tool merely passes through (an OpenCode gateway or local server).
fn request_count_provider(
    client: &str,
    parser_version: &str,
    provider: &str,
) -> Option<&'static str> {
    if client == T3_CODE_CLIENT {
        let allowed: &[&'static str] = match parser_version {
            CODEX_PARSER_VERSION => &["openai"],
            CLAUDE_PARSER_VERSION => &["anthropic", "amazon-bedrock", "google-vertex"],
            _ => &[],
        };
        return allowed.iter().copied().find(|allowed| *allowed == provider);
    }
    let allowed: &[&'static str] = match client {
        CLAUDE_CLIENT => &["anthropic", "amazon-bedrock", "google-vertex"],
        CODEX_CLIENT => &["openai"],
        OPENCODE_CLIENT => &["anthropic", "openai", "google", "xai"],
        KIMI_CLIENT => &["moonshot"],
        _ => &[],
    };
    allowed.iter().copied().find(|allowed| *allowed == provider)
}

#[cfg(test)]
mod t3_contract_tests {
    use super::*;

    fn t3_metric(
        parser: &str,
        metric_version: &str,
        provider: Option<&str>,
        source_kind: &str,
    ) -> TurnMetric {
        let mut metric = TurnMetric::new_observed(
            "native-id-stays-local".into(),
            DateTime::from_timestamp(1_797_057_600, 0).unwrap(),
            Some("claude-sonnet-4-5".into()),
            400,
            10.0,
            Some("2.1.0".into()),
            None,
            Some(source_kind.into()),
            provider.map(str::to_owned),
            Some("high".into()),
            T3_CODE_CLIENT,
            parser,
            metric_version,
        );
        metric.codex_ttft_seconds = Some(0.5);
        if parser == ANTIGRAVITY_PARSER_VERSION {
            metric.surface = Some(ToolSurface::Other);
        }
        if source_kind == "primary" {
            metric.delegated_output_tokens = Some(0);
        }
        metric
    }

    fn outcome(parser: &'static str, provider: &str) -> RequestOutcome {
        RequestOutcome::new(
            "native-outcome-dedupe-key".into(),
            DateTime::from_timestamp(1_797_057_600, 0).unwrap(),
            T3_CODE_CLIENT,
            Some("2.1.0".into()),
            parser,
            Some("claude-sonnet-4-5"),
            Some(provider),
            RequestOutcomeKind::Succeeded,
        )
        .unwrap()
    }

    #[test]
    fn only_the_native_t3_tuple_contracts_share_and_keep_their_semantics() {
        let codex = t3_metric(
            CODEX_PARSER_VERSION,
            CODEX_METRIC_VERSION,
            Some("openai"),
            "primary",
        );
        let codex_sample = SharedSample::from_metric(&codex, Uuid::new_v4()).unwrap();
        assert_eq!(codex_sample.client, T3_CODE_CLIENT);
        assert_eq!(codex_sample.parser_version, CODEX_PARSER_VERSION);
        assert_eq!(codex_sample.metric_version, CODEX_METRIC_VERSION);
        assert_eq!(codex_sample.provider, "openai");
        assert_eq!(codex_sample.ttft_ms, Some(500.0));
        assert_eq!(codex_sample.app_version, APP_VERSION);

        let claude = t3_metric(
            CLAUDE_PARSER_VERSION,
            CLAUDE_METRIC_VERSION,
            Some("amazon-bedrock"),
            "primary",
        );
        let mut claude = claude;
        claude.set_prompt_cache(Some(100), Some(30), Some(20));
        let claude_sample = SharedSample::from_metric(&claude, Uuid::new_v4()).unwrap();
        assert_eq!(claude_sample.provider, "amazon-bedrock");
        assert_eq!(claude_sample.ttft_ms, None);
        assert_eq!(claude_sample.input_tokens, Some(100));
        assert_eq!(claude_sample.cache_read_input_tokens, Some(30));
        assert_eq!(claude_sample.cache_write_input_tokens, Some(20));

        let subagent = t3_metric(
            CLAUDE_PARSER_VERSION,
            CLAUDE_SUBAGENT_METRIC_VERSION,
            Some("google-vertex"),
            "subagent",
        );
        let subagent_sample = SharedSample::from_metric(&subagent, Uuid::new_v4()).unwrap();
        assert_eq!(subagent_sample.provider, "google-vertex");
        assert_eq!(subagent_sample.source_kind, "subagent");
        assert_eq!(subagent_sample.delegated_output_tokens, None);

        let antigravity = t3_metric(
            ANTIGRAVITY_PARSER_VERSION,
            ANTIGRAVITY_METRIC_VERSION,
            Some("google"),
            "primary",
        );
        let antigravity_sample = SharedSample::from_metric(&antigravity, Uuid::new_v4()).unwrap();
        assert_eq!(antigravity_sample.provider, "google");
        assert_eq!(antigravity_sample.surface, Some(ToolSurface::Other));

        let invalid = t3_metric(
            CODEX_PARSER_VERSION,
            CLAUDE_METRIC_VERSION,
            Some("openai"),
            "primary",
        );
        assert!(SharedSample::from_metric(&invalid, Uuid::new_v4()).is_none());

        let mut unsafe_cache = t3_metric(
            CODEX_PARSER_VERSION,
            CODEX_METRIC_VERSION,
            Some("openai"),
            "primary",
        );
        unsafe_cache.set_prompt_cache(Some(100), Some(20), Some(10));
        assert!(SharedSample::from_metric(&unsafe_cache, Uuid::new_v4()).is_none());
    }

    #[test]
    fn t3_request_outcomes_use_parser_specific_provider_allowlists() {
        assert_eq!(
            CountKey::of(&outcome(CODEX_PARSER_VERSION, "openai"))
                .unwrap()
                .provider,
            "openai"
        );
        assert!(CountKey::of(&outcome(CODEX_PARSER_VERSION, "anthropic")).is_none());
        assert_eq!(
            CountKey::of(&outcome(CLAUDE_PARSER_VERSION, "amazon-bedrock"))
                .unwrap()
                .provider,
            "amazon-bedrock"
        );
        assert!(CountKey::of(&outcome(CLAUDE_PARSER_VERSION, "openai")).is_none());
        assert!(CountKey::of(&outcome(ANTIGRAVITY_PARSER_VERSION, "google")).is_none());
    }
}

/// How many requests of one model succeeded and failed on the provider's side during one
/// five-minute period (contract "Request outcomes (0.1.22)"). A strictly allowlisted row like a
/// sample, with no error text and nothing that identifies a turn.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedRequestCount {
    pub count_id: Uuid,
    pub observed_at: String,
    pub client: String,
    pub client_version: String,
    pub app_version: &'static str,
    pub parser_version: String,
    pub metric_version: String,
    pub model: String,
    pub provider: String,
    pub succeeded: u32,
    pub overloaded: u32,
    pub server_error: u32,
    /// Requests the provider rejected as too many while the plan had quota left (contract
    /// "Provider throttling (0.1.24)"). Always sent, 0 when none.
    pub throttled: u32,
    /// Requests the provider's network edge blocked before they reached the model (contract
    /// "Provider edge blocks (0.1.31)"). Always sent from 0.1.31, 0 when none.
    pub blocked: u32,
}

/// The samples and request-count entries one upload carries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UploadBatch {
    pub samples: Vec<SharedSample>,
    pub request_counts: Vec<SharedRequestCount>,
}

impl UploadBatch {
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty() && self.request_counts.is_empty()
    }

    /// Takes the last items off until the signed body fits: entries first, then samples (one
    /// always stays), so a request never exceeds the limit and never stalls the queue.
    fn fit_request_size(&mut self, now: DateTime<Utc>) {
        let too_big = |batch: &Self| {
            envelope_value(&batch.samples, &batch.request_counts, now)
                .and_then(|value| Ok(serde_json::to_vec(&value)?))
                .map_or(true, |body| body.len() > MAX_REQUEST_BYTES)
        };
        while too_big(self) && !self.request_counts.is_empty() {
            self.request_counts.pop();
        }
        while too_big(self) && self.samples.len() > 1 {
            self.samples.pop();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedSampleEnvelope {
    pub schema_version: u8,
    pub sent_at: String,
    pub samples: Vec<SharedSample>,
    pub request_counts: Vec<SharedRequestCount>,
}

fn safe_identifier(value: &str, maximum: usize, plus_allowed: bool) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'.' | b'_' | b'-')
                || plus_allowed && byte == b'+'
        })
}

/// The upload slot for a sample queued at `queued_at`. Slots use five-minute UTC boundaries and
/// the queue time is shifted back one minute so records arriving within a slot map together.
fn upload_slot(sample: &SharedSample, queued_at: DateTime<Utc>) -> Option<i64> {
    let period_start = DateTime::parse_from_rfc3339(&sample.observed_at)
        .ok()?
        .timestamp();
    Some(slot_after(period_start, queued_at))
}

/// The slot of something queued at `queued_at` that belongs to the period starting at
/// `period_start`: max(bucket + 300, ceil((queued_at - 60) / 300) * 300), preserving fractions.
fn slot_after(period_start: i64, queued_at: DateTime<Utc>) -> i64 {
    let shifted_seconds = queued_at.timestamp() - 60;
    let floor = shifted_seconds.div_euclid(OBSERVED_PERIOD_SECONDS) * OBSERVED_PERIOD_SECONDS;
    let exactly_on_boundary = shifted_seconds.rem_euclid(OBSERVED_PERIOD_SECONDS) == 0
        && queued_at.timestamp_subsec_nanos() == 0;
    let queued_slot = if exactly_on_boundary {
        floor
    } else {
        floor + OBSERVED_PERIOD_SECONDS
    };
    queued_slot.max(period_start + OBSERVED_PERIOD_SECONDS)
}

fn format_date(date: DateTime<Utc>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Secs, true)
}
