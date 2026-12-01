use super::{mime_size, reject_unsupported_fields};
use crate::mail::Attachment;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{Map, Value};

pub(super) fn parse(value: Option<&Value>) -> Result<(Vec<Attachment>, usize), String> {
    let Some(value) = value else {
        return Ok((Vec::new(), 0));
    };
    let values = value
        .as_array()
        .ok_or_else(|| "SES Content.Simple.Attachments must be an array".to_string())?;
    let mut attachments = Vec::with_capacity(values.len());
    let mut size = 0;
    for value in values {
        let (attachment, mime_bytes) = parse_attachment(value)?;
        attachments.push(attachment);
        size += mime_bytes;
    }
    Ok((attachments, size))
}

fn parse_attachment(value: &Value) -> Result<(Attachment, usize), String> {
    let fields = value
        .as_object()
        .ok_or_else(|| "SES attachments must contain objects".to_string())?;
    reject_unsupported_fields(
        fields,
        &[
            "FileName",
            "RawContent",
            "ContentType",
            "ContentDisposition",
            "ContentId",
            "ContentDescription",
            "ContentTransferEncoding",
        ],
        "SES attachment",
    )?;
    let filename = text_field(fields, "FileName", 1, 255)?
        .ok_or_else(|| "SES attachment FileName is required".to_string())?;
    let content_type =
        text_field(fields, "ContentType", 1, 78)?.unwrap_or("application/octet-stream");
    let content_id = text_field(fields, "ContentId", 1, 78)?;
    let description = text_field(fields, "ContentDescription", 0, 1000)?;
    let disposition = match fields.get("ContentDisposition") {
        None => None,
        Some(value) if value == "ATTACHMENT" => Some("attachment".to_string()),
        Some(value) if value == "INLINE" => Some("inline".to_string()),
        Some(_) => {
            return Err("SES attachment ContentDisposition must be ATTACHMENT or INLINE".into())
        }
    };
    let encoded = fields
        .get("RawContent")
        .and_then(Value::as_str)
        .ok_or_else(|| "SES attachment RawContent is required".to_string())?;
    let content = STANDARD
        .decode(encoded)
        .map_err(|_| "SES attachment RawContent must be valid base64".to_string())?;
    let content_size = match fields.get("ContentTransferEncoding") {
        None => content.len(),
        Some(value) if value == "SEVEN_BIT" => content.len(),
        Some(value) if value == "BASE64" => mime_size::base64(content.len()),
        Some(value) if value == "QUOTED_PRINTABLE" => quoted_printable_size(&content),
        Some(_) => return Err("SES attachment ContentTransferEncoding is invalid".into()),
    };
    let attachment = Attachment {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        content,
        disposition,
        content_id: content_id.map(str::to_string),
    };
    let description_size =
        description.map_or(0, |text| "Content-Description: \r\n".len() + text.len());
    let size = mime_size::attachment_headers(&attachment) + content_size + description_size;
    Ok((attachment, size))
}

fn text_field<'a>(
    fields: &'a Map<String, Value>,
    name: &str,
    min: usize,
    max: usize,
) -> Result<Option<&'a str>, String> {
    fields
        .get(name)
        .map(|value| {
            value
                .as_str()
                .filter(|text| (min..=max).contains(&text.chars().count()) && !text.contains(['\r', '\n']))
                .ok_or_else(|| format!("SES attachment {name} must contain {min} to {max} characters and no line breaks"))
        })
        .transpose()
}

fn quoted_printable_size(bytes: &[u8]) -> usize {
    let mut size = 0;
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        let mut column = 0;
        let (line, line_break) = line.strip_suffix(b"\n").map_or((line, 0), |data| {
            (data.strip_suffix(b"\r").unwrap_or(data), 2)
        });
        for (index, &byte) in line.iter().enumerate() {
            let width = match byte {
                33..=60 | 62..=126 => 1,
                b' ' | b'\t' if index + 1 < line.len() => 1,
                _ => 3,
            };
            if column + width > 75 {
                size += 3; // Soft line break: =CRLF.
                column = 0;
            }
            size += width;
            column += width;
        }
        size += line_break;
    }
    size
}

#[cfg(test)]
mod tests {
    use super::quoted_printable_size;

    #[test]
    fn should_measure_the_size_of_a_quoted_printable_attachment() {
        // Arrange a line that needs a soft break and a line with trailing space.
        let mut content = vec![b'a'; 74];
        content.extend_from_slice(b"\xff\xff\r\nb \r\n");

        // Act by measuring the encoded representation.
        let encoded_size = quoted_printable_size(&content);

        // Assert that escapes, physical line breaks and the soft break count.
        assert_eq!(encoded_size, 74 + 3 + 6 + 2 + 1 + 3 + 2);
    }
}
