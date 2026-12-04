//! Durable standard queues fed by SES event simulation.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

pub const ACCOUNT_ID: &str = "000000000000";

#[derive(Debug, Deserialize, Serialize)]
pub struct QueueMessage {
    pub id: uuid::Uuid,
    pub body: String,
    pub sent_at_ms: i64,
    pub visible_at_ms: i64,
    pub receipt_handle: Option<String>,
    pub receive_count: u64,
    pub first_received_at_ms: Option<i64>,
}

#[derive(Debug)]
pub struct ReceivePage {
    pub messages: Vec<QueueMessage>,
    pub next_visible_at_ms: Option<i64>,
}

/// Only the queue operations needed by the SES event publisher and local consumers.
pub trait QueueStore: Send + Sync {
    /// # Errors
    /// The name is invalid or the queue cannot be created.
    fn ensure(&self, queue: &str) -> Result<()>;
    /// # Errors
    /// The name is invalid or the store cannot be read.
    fn exists(&self, queue: &str) -> Result<bool>;
    /// # Errors
    /// The queue is missing or visibility cannot be recorded.
    fn receive(&self, queue: &str, limit: usize, visibility_secs: u32) -> Result<ReceivePage>;
    /// # Errors
    /// The queue is missing or the acknowledgement write fails.
    fn delete_batch(&self, queue: &str, receipts: &[&str]) -> Result<Vec<bool>>;
    /// # Errors
    /// The queue is missing or the visibility write fails.
    fn change_visibility(&self, queue: &str, receipt: &str, seconds: u32) -> Result<bool>;
    /// # Errors
    /// The queue is missing or its messages cannot be read.
    fn inspect(
        &self,
        queue: &str,
        after: Option<uuid::Uuid>,
        limit: usize,
    ) -> Result<Vec<QueueMessage>>;
    /// # Errors
    /// The queue is missing or its messages cannot be deleted.
    fn purge(&self, queue: &str) -> Result<()>;
    fn changed(&self) -> &Notify;
}

/// Validates a standard SQS queue name.
///
/// # Errors
/// Returns an error if it cannot name a standard queue.
pub fn validate_name(queue: &str) -> Result<()> {
    if queue.is_empty()
        || queue.len() > 80
        || !queue
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::InvalidRequest(
            "Queue names require 1-80 ASCII letters, digits, hyphens or underscores".into(),
        ));
    }
    Ok(())
}
