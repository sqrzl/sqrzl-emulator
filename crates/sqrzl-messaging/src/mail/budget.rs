use crate::capture::budget::{json_bytes, CaptureBudget, ENVELOPE_BYTES};
use crate::capture::RepeatabilityRecord;
use crate::error::{Error, Result};
use crate::mail::{Address, Attachment, Message, ALL_MAILBOX};
use serde::Serialize;

// Allows a provider-sized attachment with ordinary recipient fan-out while
// bounding the decoded copies and the JSON retained for atomic publication.
const MAX_ATTACHMENT_CAPTURE_BYTES: u64 = 320 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct MailBudget {
    message: CaptureBudget,
    attachment_bytes: u64,
}

impl MailBudget {
    fn charge_attachments(
        &mut self,
        attachments: &[Attachment],
        decoded_copies: u64,
        json_copies: u64,
    ) -> Result<u64> {
        let mut encoded_bytes = 0;
        for attachment in attachments {
            let len = attachment.content.len();
            let encoded = base64::encoded_len(len, true).ok_or(Error::AttachmentCaptureTooLarge)?;
            encoded_bytes += encoded as u64;
            self.attachment_bytes = self
                .attachment_bytes
                .saturating_add((len as u64).saturating_mul(decoded_copies))
                .saturating_add((encoded as u64).saturating_mul(json_copies));
            if self.attachment_bytes > MAX_ATTACHMENT_CAPTURE_BYTES {
                return Err(Error::AttachmentCaptureTooLarge);
            }
        }
        Ok(encoded_bytes)
    }
}

/// Measures retained summary fields without copying bodies or attachments.
pub(crate) fn summary_bytes(
    from: &Address,
    to: &[Address],
    cc: &[Address],
    bcc: &[Address],
    subject: &str,
    thread_id: Option<&str>,
) -> Result<u64> {
    #[derive(Serialize)]
    struct Summary<'a> {
        from: &'a Address,
        to: &'a [Address],
        cc: &'a [Address],
        bcc: &'a [Address],
        subject: &'a str,
        thread_id: Option<&'a str>,
    }
    json_bytes(&Summary {
        from,
        to,
        cc,
        bcc,
        subject,
        thread_id,
    })
}

pub(crate) fn add_message(
    budget: &mut MailBudget,
    message: &impl Serialize,
    attachments: &[Attachment],
    summary_bytes: u64,
    raw_bytes: u64,
    recipients: impl Iterator<Item = String>,
) -> Result<()> {
    let mut targets = recipients.collect::<Vec<_>>();
    targets.sort();
    targets.dedup();
    let count = targets.len() as u64;
    let encoded = budget.charge_attachments(attachments, 3 + count, 1 + count)?;
    let bytes = json_bytes(message)? - encoded;
    let budget = &mut budget.message;
    // Source payload, the batch request clone, and one transient prepared copy.
    budget.copies(bytes, 3)?;
    for target in targets
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(ALL_MAILBOX))
    {
        budget.add(bytes)?;
        budget.copies(summary_bytes, 2)?;
        // Stored envelope, transaction metadata, generated identifiers and paths.
        budget.add(ENVELOPE_BYTES * 3 + target.len() as u64)?;
        budget.add(raw_bytes)?;
        if target != ALL_MAILBOX {
            budget.add(bytes)?;
        }
    }
    Ok(())
}

pub(crate) fn check_messages<'a>(
    messages: impl Iterator<Item = &'a Message>,
    records: &[RepeatabilityRecord],
) -> Result<()> {
    let mut budget = MailBudget::default();
    for message in messages {
        add_message(
            &mut budget,
            message,
            &message.attachments,
            summary_bytes(
                &message.from,
                &message.to,
                &message.cc,
                &message.bcc,
                &message.subject,
                message.thread_id.as_deref(),
            )?,
            message.raw_mime.as_ref().map_or(0, |raw| raw.len() as u64),
            message
                .recipients()
                .into_iter()
                .map(crate::mail::Address::mailbox_key),
        )?;
    }
    budget.message.records(records)
}

pub(crate) fn check_single_copy(message: &Message, mailbox: &str, id: &str) -> Result<()> {
    let mut budget = MailBudget::default();
    let encoded = budget.charge_attachments(&message.attachments, 2, 1)?;
    let budget = &mut budget.message;
    // Input message, prepared result and serialized JSON buffer.
    budget.copies(json_bytes(message)? - encoded, 3)?;
    budget.copies(
        summary_bytes(
            &message.from,
            &message.to,
            &message.cc,
            &message.bcc,
            &message.subject,
            message.thread_id.as_deref(),
        )?,
        2,
    )?;
    budget.add(message.raw_mime.as_ref().map_or(0, |raw| raw.len() as u64))?;
    budget.add(ENVELOPE_BYTES * 3 + mailbox.len() as u64 + id.len() as u64)
}

pub(crate) fn check_streamed_message(
    message: &Message,
    mailboxes: &[String],
    records: &[RepeatabilityRecord],
) -> Result<()> {
    let mut budget = CaptureBudget::default();
    budget.add(json_bytes(message)?)?;
    let summary = summary_bytes(
        &message.from,
        &message.to,
        &message.cc,
        &message.bcc,
        &message.subject,
        message.thread_id.as_deref(),
    )?;
    for mailbox in mailboxes {
        budget.add(summary + ENVELOPE_BYTES * 3 + mailbox.len() as u64)?;
    }
    budget.records(records)
}
