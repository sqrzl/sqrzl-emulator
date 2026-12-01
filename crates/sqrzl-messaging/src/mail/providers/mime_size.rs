//! Estimates the size of email assembled by the providers, including MIME
//! boundaries, headers, and the selected wire encoding of each attachment.

use crate::mail::{Address, Attachment};

pub(super) fn base64(bytes: usize) -> usize {
    let encoded = ::base64::encoded_len(bytes, true).expect("bounded attachment length");
    encoded + encoded.div_ceil(76) * 2
}

pub(super) fn attachment_headers(attachment: &Attachment) -> usize {
    // Part boundary, MIME header names, encoding name, and line ends.
    128 + attachment.filename.len() * 2
        + attachment.content_type.len()
        + attachment.disposition.as_ref().map_or(0, String::len)
        + attachment.content_id.as_ref().map_or(0, String::len)
}

pub(super) fn message<'a>(
    subject: &str,
    addresses: impl Iterator<Item = &'a Address>,
    headers: impl Iterator<Item = (&'a String, &'a String)>,
    body_text: Option<&str>,
    body_html: Option<&str>,
) -> usize {
    // Generated top-level headers, multipart framing, and the closing boundary.
    256 + subject.len()
        + addresses
            .map(|address| address.email.len() + address.name.as_ref().map_or(0, String::len) + 4)
            .sum::<usize>()
        + headers
            .map(|(name, value)| name.len() + value.len() + 4)
            .sum::<usize>()
        + [body_text, body_html]
            .into_iter()
            .flatten()
            .map(|body| body.len() + 96)
            .sum::<usize>()
}
