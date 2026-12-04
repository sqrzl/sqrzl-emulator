//! AWS SQS consumer API for queues populated by SES events.

use crate::body::Body;
use crate::mail::MailStore;
use crate::server::{RequestExt, ResponseBuilder};
use crate::{Config, Error};
use http::{HeaderMap, Method, StatusCode};
use hyper::Response;
use serde::Deserialize;
use serde_json::{json, Value};
use sqrzl_messaging::mail::queues::{validate_name, QueueMessage, QueueStore, ACCOUNT_ID};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

const JSON_TYPE: &str = "application/x-amz-json-1.0";
pub(super) const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const TARGET: &str = "AmazonSQS.";

pub(super) fn matches_head(headers: &HeaderMap) -> bool {
    headers
        .get("x-amz-target")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|target| target.starts_with(TARGET))
}

struct ApiError {
    code: &'static str,
    message: String,
    status: StatusCode,
}

impl ApiError {
    fn bad(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            status: StatusCode::BAD_REQUEST,
        }
    }
}

impl From<Error> for ApiError {
    fn from(err: Error) -> Self {
        match err {
            Error::MessageNotFound => {
                Self::bad("QueueDoesNotExist", "The specified queue does not exist.")
            }
            Error::InvalidRequest(message) => Self::bad("InvalidParameterValue", message),
            other => Self {
                code: "InternalError",
                message: other.to_string(),
                status: StatusCode::INTERNAL_SERVER_ERROR,
            },
        }
    }
}

pub(super) fn overloaded() -> Response<Body> {
    let mut response = error_response(&ApiError {
        code: "ServiceUnavailable",
        message: "Emulator capacity exhausted or draining.".into(),
        status: StatusCode::SERVICE_UNAVAILABLE,
    });
    response
        .headers_mut()
        .insert("retry-after", http::HeaderValue::from_static("1"));
    response
        .headers_mut()
        .insert("connection", http::HeaderValue::from_static("close"));
    response
}

pub(super) fn body_error(oversized: bool) -> Response<Body> {
    if oversized {
        error_response(&ApiError {
            code: "RequestTooLong",
            message: "SQS request exceeds the configured size limit.".into(),
            status: StatusCode::PAYLOAD_TOO_LARGE,
        })
    } else {
        error_response(&ApiError::bad(
            "InvalidRequest",
            "Incomplete SQS request body.",
        ))
    }
}

fn error_response(error: &ApiError) -> Response<Body> {
    ResponseBuilder::new(error.status)
        .content_type(JSON_TYPE)
        .header("x-amzn-requestid", &uuid::Uuid::new_v4().to_string())
        .header("x-amzn-errortype", error.code)
        .body_str(&json!({"__type": error.code, "message": error.message}).to_string())
        .build()
}

pub(super) async fn handle(
    mail: Arc<dyn MailStore>,
    config: Arc<Config>,
    req: &RequestExt,
) -> Response<Body> {
    match dispatch(&mail, &config, req).await {
        Ok(value) => ResponseBuilder::new(StatusCode::OK)
            .content_type(JSON_TYPE)
            .header("x-amzn-requestid", &uuid::Uuid::new_v4().to_string())
            .body_str(&value.to_string())
            .build(),
        Err(error) => error_response(&error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Receive {
    #[serde(default = "one")]
    max_number_of_messages: usize,
    #[serde(default)]
    wait_time_seconds: u32,
    #[serde(default = "default_visibility")]
    visibility_timeout: u32,
    #[serde(default)]
    attribute_names: Vec<String>,
    #[serde(default)]
    message_system_attribute_names: Vec<String>,
}

const fn one() -> usize {
    1
}
const fn default_visibility() -> u32 {
    30
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatchEntry {
    id: String,
    receipt_handle: String,
}

async fn dispatch(
    mail: &Arc<dyn MailStore>,
    config: &Config,
    req: &RequestExt,
) -> Result<Value, ApiError> {
    if req.method() != Method::POST {
        return Err(ApiError::bad("InvalidRequest", "SQS requires HTTP POST."));
    }
    if !sqrzl_core::auth::aws_request::authorized(req, config, "sqs") {
        return Err(ApiError {
            code: "AccessDenied",
            message: "Invalid SQS credentials.".into(),
            status: StatusCode::FORBIDDEN,
        });
    }
    let operation = req
        .header("x-amz-target")
        .and_then(|target| target.strip_prefix(TARGET))
        .unwrap_or_default();
    let document: Value = serde_json::from_slice(&req.body)
        .map_err(|_| ApiError::bad("InvalidRequest", "Invalid SQS JSON request."))?;
    let queues = tokio::task::block_in_place(|| mail.ses_queues())?;
    if operation == "GetQueueUrl" {
        let queue = required_string(&document, "QueueName")?;
        require_exists(queues.as_ref(), queue)?;
        let host = req
            .host()
            .or_else(|| req.uri.authority().map(http::uri::Authority::as_str))
            .and_then(|value| value.parse::<http::uri::Authority>().ok())
            .filter(|authority| !authority.as_str().contains('@'))
            .ok_or_else(|| ApiError::bad("InvalidAddress", "An HTTP Host is required."))?;
        let scheme = req.uri.scheme_str().unwrap_or("http");
        return Ok(json!({ "QueueUrl": format!("{scheme}://{host}/{ACCOUNT_ID}/{queue}") }));
    }
    let queue = queue_name(required_string(&document, "QueueUrl")?)?;
    match operation {
        "ReceiveMessage" => {
            let receive: Receive = serde_json::from_value(document.clone())
                .map_err(|error| ApiError::bad("InvalidParameterValue", error.to_string()))?;
            receive_messages(queues.as_ref(), queue, &receive, config).await
        }
        "DeleteMessage" => {
            let receipt = required_string(&document, "ReceiptHandle")?;
            let deleted = tokio::task::block_in_place(|| queues.delete_batch(queue, &[receipt]))?;
            if deleted == [true] {
                Ok(json!({}))
            } else {
                Err(invalid_receipt())
            }
        }
        "DeleteMessageBatch" => delete_batch(queues.as_ref(), queue, &document),
        "ChangeMessageVisibility" => {
            let receipt = required_string(&document, "ReceiptHandle")?;
            let visibility = document
                .get("VisibilityTimeout")
                .and_then(Value::as_u64)
                .filter(|seconds| *seconds <= 43_200)
                .and_then(|seconds| u32::try_from(seconds).ok())
                .ok_or_else(|| {
                    ApiError::bad(
                        "InvalidParameterValue",
                        "VisibilityTimeout must be between 0 and 43200.",
                    )
                })?;
            let changed = tokio::task::block_in_place(|| {
                queues.change_visibility(queue, receipt, visibility)
            })?;
            if changed {
                Ok(json!({}))
            } else {
                Err(invalid_receipt())
            }
        }
        _ => Err(ApiError::bad(
            "UnsupportedOperation",
            "Unsupported SQS consumer operation.",
        )),
    }
}

fn require_exists(queues: &dyn QueueStore, queue: &str) -> Result<(), ApiError> {
    if tokio::task::block_in_place(|| queues.exists(queue))? {
        Ok(())
    } else {
        Err(Error::MessageNotFound.into())
    }
}

fn required_string<'a>(document: &'a Value, name: &str) -> Result<&'a str, ApiError> {
    document
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::bad("MissingParameter", format!("{name} is required.")))
}

fn queue_name(url: &str) -> Result<&str, ApiError> {
    let (_, path) = url
        .split_once("://")
        .filter(|(scheme, _)| matches!(*scheme, "http" | "https"))
        .and_then(|(_, rest)| rest.split_once('/'))
        .ok_or_else(|| {
            ApiError::bad("InvalidAddress", "QueueUrl must be an absolute queue URL.")
        })?;
    let name = path
        .strip_prefix(ACCOUNT_ID)
        .and_then(|rest| rest.strip_prefix('/'))
        .ok_or_else(|| {
            ApiError::bad(
                "InvalidAddress",
                "QueueUrl does not identify a Sqrzl queue.",
            )
        })?;
    validate_name(name)?;
    Ok(name)
}

fn invalid_receipt() -> ApiError {
    ApiError::bad(
        "ReceiptHandleIsInvalid",
        "The receipt handle is invalid for this queue.",
    )
}

fn delete_batch(queues: &dyn QueueStore, queue: &str, document: &Value) -> Result<Value, ApiError> {
    let entries: Vec<BatchEntry> = serde_json::from_value(
        document
            .get("Entries")
            .cloned()
            .unwrap_or_else(|| json!([])),
    )
    .map_err(|error| ApiError::bad("InvalidParameterValue", error.to_string()))?;
    if entries.is_empty() {
        return Err(ApiError::bad(
            "EmptyBatchRequest",
            "Entries must contain at least one request.",
        ));
    }
    if entries.len() > 10 {
        return Err(ApiError::bad(
            "TooManyEntriesInBatchRequest",
            "At most 10 entries are supported.",
        ));
    }
    let mut ids = HashSet::new();
    for entry in &entries {
        if validate_name(&entry.id).is_err() {
            return Err(ApiError::bad(
                "InvalidBatchEntryId",
                "Invalid batch entry ID.",
            ));
        }
        if !ids.insert(&entry.id) {
            return Err(ApiError::bad(
                "BatchEntryIdsNotDistinct",
                "Batch entry IDs must be distinct.",
            ));
        }
    }
    let receipts: Vec<_> = entries
        .iter()
        .map(|entry| entry.receipt_handle.as_str())
        .collect();
    let results = tokio::task::block_in_place(|| queues.delete_batch(queue, &receipts))?;
    let mut successful = Vec::new();
    let mut failed = Vec::new();
    for (entry, deleted) in entries.into_iter().zip(results) {
        if deleted {
            successful.push(json!({ "Id": entry.id }));
        } else {
            let error = invalid_receipt();
            failed.push(json!({
                "Id": entry.id, "Code": error.code, "Message": error.message, "SenderFault": true
            }));
        }
    }
    Ok(json!({ "Successful": successful, "Failed": failed }))
}

async fn receive_messages(
    queues: &dyn QueueStore,
    queue: &str,
    receive: &Receive,
    config: &Config,
) -> Result<Value, ApiError> {
    if !(1..=10).contains(&receive.max_number_of_messages)
        || receive.wait_time_seconds > 20
        || receive.visibility_timeout > 43_200
    {
        return Err(ApiError::bad("InvalidParameterValue",
            "MaxNumberOfMessages must be 1–10, WaitTimeSeconds 0–20, and VisibilityTimeout 0–43200."));
    }
    let deadline = Instant::now() + Duration::from_secs(receive.wait_time_seconds.into());
    loop {
        let changed = queues.changed().notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        let page = tokio::task::block_in_place(|| {
            queues.receive(
                queue,
                receive.max_number_of_messages,
                receive.visibility_timeout,
            )
        })?;
        if !page.messages.is_empty() {
            let messages: Vec<_> = page
                .messages
                .iter()
                .map(|message| sdk_message(message, receive))
                .collect();
            return Ok(json!({ "Messages": messages }));
        }
        if Instant::now() >= deadline {
            return Ok(json!({}));
        }
        let wake_at = page.next_visible_at_ms.map_or(deadline, |visibility| {
            let delay = visibility.saturating_sub(chrono::Utc::now().timestamp_millis());
            deadline.min(Instant::now() + Duration::from_millis(u64::try_from(delay).unwrap_or(0)))
        });
        tokio::select! {
            () = config.runtime.cancelled() => return Ok(json!({})),
            () = changed => {},
            () = tokio::time::sleep_until(wake_at) => {},
        }
    }
}

fn sdk_message(message: &QueueMessage, receive: &Receive) -> Value {
    let mut result = json!({
        "MessageId": message.id,
        "ReceiptHandle": message.receipt_handle,
        "MD5OfBody": format!("{:x}", md5::compute(message.body.as_bytes())),
        "Body": message.body,
    });
    let requested = |name| {
        receive
            .attribute_names
            .iter()
            .chain(&receive.message_system_attribute_names)
            .any(|item| item == name || item == "All")
    };
    let mut attributes = serde_json::Map::new();
    for (name, value) in [
        ("ApproximateReceiveCount", message.receive_count.to_string()),
        (
            "ApproximateFirstReceiveTimestamp",
            message.first_received_at_ms.unwrap_or_default().to_string(),
        ),
        ("SentTimestamp", message.sent_at_ms.to_string()),
        ("SenderId", ACCOUNT_ID.to_string()),
    ] {
        if requested(name) {
            attributes.insert(name.to_string(), Value::String(value));
        }
    }
    if !attributes.is_empty() {
        result["Attributes"] = Value::Object(attributes);
    }
    result
}
