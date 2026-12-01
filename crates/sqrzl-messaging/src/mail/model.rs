//! Domain model for captured email messages.
//!
//! This mirrors the *shape* of `crate::models` (plain serde-friendly structs) but
//! is deliberately independent of it: mail has no bucket/key concept.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Which source protocol/provider a captured message arrived through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceProtocol {
    Smtp,
    SendGrid,
    Ses,
    Acs,
}

/// A single named email address (e.g. `"Alice" <alice@example.com>`, or a bare address).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Address {
    #[must_use]
    pub fn new(email: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            name: None,
        }
    }

    /// The lowercased, trimmed address used as a mailbox key.
    #[must_use]
    pub fn mailbox_key(&self) -> String {
        self.email.trim().to_ascii_lowercase()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attachment {
    pub filename: String,
    pub content_type: String,
    #[serde(with = "attachment_content")]
    pub content: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
}

mod attachment_content {
    use base64::{display::Base64Display, engine::general_purpose::STANDARD, Engine as _};
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&Base64Display::new(bytes, &STANDARD))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(decoder: D) -> Result<Vec<u8>, D::Error> {
        struct Content;

        impl<'de> serde::de::Visitor<'de> for Content {
            type Value = Vec<u8>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("base64 attachment content or a legacy byte array")
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                STANDARD.decode(value).map_err(E::custom)
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                seq: A,
            ) -> Result<Self::Value, A::Error> {
                Vec::deserialize(serde::de::value::SeqAccessDeserializer::new(seq))
            }
        }

        decoder.deserialize_any(Content)
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::Attachment;

    #[test]
    fn should_preserve_bytes_when_reading_a_legacy_attachment() {
        // Arrange a capture made before attachments were stored as base64.
        let old = r#"{"filename":"capture.bin","content_type":"application/octet-stream","content":[0,127,255]}"#;

        // Act by reopening the original and compact representations.
        let attachment: Attachment = serde_json::from_str(old).unwrap();
        let compact = serde_json::to_string(&attachment).unwrap();
        let reopened: Attachment = serde_json::from_str(&compact).unwrap();

        // Assert the persisted content stays intact.
        assert!(compact.contains(r#""content":"AH//""#));
        assert_eq!(reopened.content, [0, 127, 255]);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    Accepted,
    Delivered,
    Bounced,
    Rejected,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeliveryStatus {
    pub state: DeliveryState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl DeliveryStatus {
    #[must_use]
    pub fn accepted(now: DateTime<Utc>) -> Self {
        Self {
            state: DeliveryState::Accepted,
            detail: None,
            updated_at: now,
        }
    }
}

/// A captured email message, as submitted by a source protocol/provider, before it
/// is fanned out into per-recipient mailbox copies (see [`crate::mail::fan_out`]).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub source_protocol: SourceProtocol,
    pub from: Address,
    #[serde(default)]
    pub to: Vec<Address>,
    #[serde(default)]
    pub cc: Vec<Address>,
    #[serde(default)]
    pub bcc: Vec<Address>,
    #[serde(default)]
    pub reply_to: Vec<Address>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub body_text: Option<String>,
    #[serde(default)]
    pub body_html: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_engagement_tracking_disabled: Option<bool>,
    #[serde(default)]
    pub provider_metadata: HashMap<String, serde_json::Value>,
    /// The full captured payload, where the source protocol makes one available
    /// (SMTP DATA), for raw download/inspection.
    #[serde(default)]
    pub raw_mime: Option<Vec<u8>>,
    #[serde(default)]
    pub thread_id: Option<String>,
}

impl Message {
    /// All recipients (To + Cc + Bcc) — the set of mailboxes this message fans out into.
    #[must_use]
    pub fn recipients(&self) -> Vec<&Address> {
        self.to
            .iter()
            .chain(self.cc.iter())
            .chain(self.bcc.iter())
            .collect()
    }
}

/// A message as filed in one mailbox (a recipient's mailbox, or the synthetic
/// [`crate::mail::ALL_MAILBOX`] outbox-wide view).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredMessage {
    pub message_id: String,
    pub mailbox: String,
    pub message: Message,
    pub delivery_status: DeliveryStatus,
    pub received_at: DateTime<Utc>,
}

impl StoredMessage {
    pub(crate) fn metadata_only(&self) -> Self {
        Self {
            message_id: self.message_id.clone(),
            mailbox: self.mailbox.clone(),
            received_at: self.received_at,
            delivery_status: self.delivery_status.clone(),
            message: Message {
                source_protocol: self.message.source_protocol,
                from: self.message.from.clone(),
                to: self.message.to.clone(),
                cc: self.message.cc.clone(),
                bcc: self.message.bcc.clone(),
                reply_to: Vec::new(),
                subject: self.message.subject.clone(),
                headers: HashMap::new(),
                body_text: None,
                body_html: None,
                attachments: Vec::new(),
                raw_mime: None,
                thread_id: self.message.thread_id.clone(),
                user_engagement_tracking_disabled: None,
                provider_metadata: self
                    .message
                    .provider_metadata
                    .get(crate::capture::TRANSACTION_METADATA)
                    .map(|id| {
                        HashMap::from([(
                            crate::capture::TRANSACTION_METADATA.to_string(),
                            id.clone(),
                        )])
                    })
                    .unwrap_or_default(),
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ListMailboxesResult {
    pub mailboxes: Vec<MailboxInfo>,
    pub next_marker: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ListMessagesParams {
    pub marker: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ListMessagesResult {
    pub messages: Vec<StoredMessage>,
    pub next_marker: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MailboxInfo {
    pub address: String,
    pub message_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_received_at: Option<DateTime<Utc>>,
}
