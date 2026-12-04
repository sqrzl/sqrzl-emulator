//! Process-local, admin-armed faults for provider requests.

use crate::body::Body;
use crate::error::{Error, Result};
use http::{HeaderValue, Response, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

const LIMIT: usize = 256;
const APPLIED_HEADER: &str = "x-sqrzl-failpoint-applied";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    S3,
    Ses,
    Twilio,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Failure {
    ServerBusy,
    OperationTimedOut,
    RequestTimeout,
    TooManyRequests,
    BadGateway,
    GatewayTimeout,
    InternalServerError,
    #[serde(rename = "timeout-before-commit")]
    TimeoutBeforeCommit,
    #[serde(rename = "timeout-after-commit")]
    TimeoutAfterCommit,
    #[serde(rename = "response-loss-after-commit")]
    ResponseLossAfterCommit,
}

impl Failure {
    fn name(self) -> &'static str {
        match self {
            Self::ServerBusy => "ServerBusy",
            Self::OperationTimedOut => "OperationTimedOut",
            Self::RequestTimeout => "RequestTimeout",
            Self::TooManyRequests => "TooManyRequests",
            Self::BadGateway => "BadGateway",
            Self::GatewayTimeout => "GatewayTimeout",
            Self::InternalServerError => "InternalServerError",
            Self::TimeoutBeforeCommit => "timeout-before-commit",
            Self::TimeoutAfterCommit => "timeout-after-commit",
            Self::ResponseLossAfterCommit => "response-loss-after-commit",
        }
    }

    fn status(self) -> Option<StatusCode> {
        Some(match self {
            Self::ServerBusy => StatusCode::SERVICE_UNAVAILABLE,
            Self::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
            Self::OperationTimedOut | Self::GatewayTimeout => StatusCode::GATEWAY_TIMEOUT,
            Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::BadGateway => StatusCode::BAD_GATEWAY,
            Self::InternalServerError => StatusCode::INTERNAL_SERVER_ERROR,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifetime {
    UntilCleared,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Times {
    Count(u32),
    Lifetime(Lifetime),
}

impl Default for Times {
    fn default() -> Self {
        Self::Count(1)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub bucket: Option<String>,
    pub key_prefix: Option<String>,
    pub recipient: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub provider: Provider,
    pub operation: Option<String>,
    #[serde(rename = "match", default)]
    pub filter: Filter,
    pub failure: Failure,
    pub delay_ms: Option<u64>,
    #[serde(default)]
    pub times: Times,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArmedRule {
    pub id: uuid::Uuid,
    #[serde(flatten)]
    pub rule: Rule,
    pub fired: u64,
    pub remaining: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    id: uuid::Uuid,
    provider: Provider,
    operation: Option<String>,
    failure: Failure,
    bucket: Option<String>,
    key: Option<String>,
    recipient: Option<String>,
    fired_at: chrono::DateTime<chrono::Utc>,
}

pub struct Target<'a> {
    pub provider: Provider,
    pub operation: Option<&'a str>,
    pub bucket: Option<&'a str>,
    pub key: Option<&'a str>,
    pub recipients: &'a [&'a str],
    pub mutation: bool,
}

#[derive(Debug, Default)]
pub struct Failpoints {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    rules: Vec<ArmedRule>,
    history: VecDeque<Hit>,
}

impl Failpoints {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Arms a rule. The first matching rule with remaining uses wins.
    ///
    /// # Errors
    /// Returns an error for invalid or unsupported filters and a full registry.
    pub fn arm(&self, rule: Rule) -> Result<ArmedRule> {
        let filter = &rule.filter;
        let valid_operation = match rule.provider {
            Provider::S3 => rule.operation.as_deref().is_none_or(is_s3_operation),
            Provider::Ses => rule.operation.as_deref().is_none_or(|op| op == "SendEmail"),
            Provider::Twilio => rule
                .operation
                .as_deref()
                .is_none_or(|op| op == "Messages.create"),
        };
        if matches!(rule.times, Times::Count(0))
            || rule.delay_ms.is_some_and(|ms| ms > 60_000)
            || !valid_operation
            || filter
                .bucket
                .as_ref()
                .is_some_and(|bucket| bucket.is_empty() || bucket.len() > 255)
            || filter
                .key_prefix
                .as_ref()
                .is_some_and(|prefix| prefix.len() > 1024)
            || filter
                .recipient
                .as_ref()
                .is_some_and(|recipient| recipient.trim().is_empty() || recipient.len() > 320)
            || (rule.provider == Provider::S3 && filter.recipient.is_some())
            || (rule.provider != Provider::S3
                && (filter.bucket.is_some() || filter.key_prefix.is_some()))
        {
            return Err(Error::InvalidRequest(
                "Invalid failpoint operation, filter, count, or delay".into(),
            ));
        }
        let remaining = match rule.times {
            Times::Count(count) => Some(count),
            Times::Lifetime(_) => None,
        };
        let mut state = self.state();
        if state.rules.len() == LIMIT {
            let expired = state
                .rules
                .iter()
                .position(|entry| entry.remaining == Some(0))
                .ok_or_else(|| Error::InvalidRequest("Too many armed failpoints".into()))?;
            state.rules.remove(expired);
        }
        let armed = ArmedRule {
            id: uuid::Uuid::new_v4(),
            rule,
            fired: 0,
            remaining,
        };
        state.rules.push(armed.clone());
        Ok(armed)
    }

    pub fn list(&self) -> Vec<ArmedRule> {
        self.state().rules.clone()
    }

    pub fn history(&self) -> Vec<Hit> {
        self.state().history.iter().cloned().collect()
    }

    pub fn clear(&self, id: Option<uuid::Uuid>) {
        self.state()
            .rules
            .retain(|entry| id.is_some_and(|id| entry.id != id));
    }

    #[must_use]
    pub fn has_armed(&self, provider: Provider) -> bool {
        self.state()
            .rules
            .iter()
            .any(|entry| entry.rule.provider == provider && entry.remaining != Some(0))
    }

    pub fn claim(&self, target: &Target<'_>) -> Option<Applied> {
        let mut state = self.state();
        let entry = state.rules.iter_mut().find(|entry| {
            let rule = &entry.rule;
            entry.remaining != Some(0)
                && rule.provider == target.provider
                && rule
                    .operation
                    .as_deref()
                    .is_none_or(|op| Some(op) == target.operation)
                && rule
                    .filter
                    .bucket
                    .as_deref()
                    .is_none_or(|bucket| Some(bucket) == target.bucket)
                && rule
                    .filter
                    .key_prefix
                    .as_deref()
                    .is_none_or(|prefix| target.key.is_some_and(|key| key.starts_with(prefix)))
                && (rule.filter.recipient.is_none() || matching_recipient(rule, target).is_some())
                && (target.mutation
                    || !matches!(
                        rule.failure,
                        Failure::ResponseLossAfterCommit | Failure::TimeoutAfterCommit
                    ))
        })?;
        if let Some(remaining) = entry.remaining.as_mut() {
            *remaining -= 1;
        }
        entry.fired = entry.fired.saturating_add(1);
        let applied = Applied {
            failure: entry.rule.failure,
            delay_ms: entry.rule.delay_ms,
        };
        let hit = Hit {
            id: entry.id,
            provider: target.provider,
            operation: target.operation.map(str::to_owned),
            failure: entry.rule.failure,
            bucket: target.bucket.map(str::to_owned),
            key: target.key.map(str::to_owned),
            recipient: matching_recipient(&entry.rule, target)
                .or_else(|| target.recipients.first().copied())
                .map(str::to_owned),
            fired_at: chrono::Utc::now(),
        };
        if state.history.len() == LIMIT {
            state.history.pop_front();
        }
        state.history.push_back(hit);
        Some(applied)
    }
}

fn matching_recipient<'a>(rule: &Rule, target: &Target<'a>) -> Option<&'a str> {
    let recipient = rule.filter.recipient.as_deref()?;
    target.recipients.iter().copied().find(|value| {
        if target.provider == Provider::Ses {
            value.eq_ignore_ascii_case(recipient)
        } else {
            *value == recipient
        }
    })
}

const S3_OPERATIONS: &[&str] = &[
    "ListBuckets",
    "ListObjects",
    "ListObjectsV2",
    "ListObjectVersions",
    "ListMultipartUploads",
    "CreateBucket",
    "DeleteBucket",
    "HeadBucket",
    "GetBucketCors",
    "PutBucketCors",
    "DeleteBucketCors",
    "GetObject",
    "PutObject",
    "DeleteObject",
    "HeadObject",
    "CopyObject",
    "CreateMultipartUpload",
    "UploadPart",
    "UploadPartCopy",
    "ListParts",
    "CompleteMultipartUpload",
    "AbortMultipartUpload",
    "DeleteObjects",
    "PostObject",
];

fn is_s3_operation(operation: &str) -> bool {
    S3_OPERATIONS.contains(&operation)
}

pub struct Applied {
    failure: Failure,
    delay_ms: Option<u64>,
}

impl Applied {
    pub async fn before(
        &self,
        error: impl FnOnce(StatusCode, &'static str) -> Response<Body>,
    ) -> Option<Response<Body>> {
        if !matches!(
            self.failure,
            Failure::TimeoutAfterCommit | Failure::ResponseLossAfterCommit
        ) {
            let default = u64::from(matches!(self.failure, Failure::TimeoutBeforeCommit)) * 1_000;
            let delay = self.delay_ms.unwrap_or(default);
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
        }
        self.failure.status().map(|status| {
            let mut response = error(status, self.failure.name());
            self.mark(&mut response);
            if matches!(
                status,
                StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
            ) {
                response
                    .headers_mut()
                    .insert("retry-after", HeaderValue::from_static("1"));
            }
            response
        })
    }

    pub async fn after(&self, mut response: Response<Body>) -> Response<Body> {
        match self.failure {
            Failure::TimeoutAfterCommit | Failure::ResponseLossAfterCommit
                if !response.status().is_success() =>
            {
                return response
            }
            Failure::TimeoutAfterCommit => {
                tokio::time::sleep(Duration::from_millis(self.delay_ms.unwrap_or(1_000))).await;
            }
            Failure::ResponseLossAfterCommit => {
                if let Some(delay) = self.delay_ms {
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
                *response.body_mut() = Body::abort(1);
            }
            _ => {}
        }
        self.mark(&mut response);
        response
    }

    fn mark(&self, response: &mut Response<Body>) {
        response.headers_mut().insert(
            APPLIED_HEADER,
            HeaderValue::from_static(self.failure.name()),
        );
    }
}
