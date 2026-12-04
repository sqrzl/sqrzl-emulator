use super::ResponseBuilder;
use crate::body::Body;
use crate::server::RequestExt as Request;
use crate::services::bucket as bucket_service;
use crate::storage::BucketStore;
use http::StatusCode;
use hyper::Response;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::Reader;

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

pub(crate) const S3_CORS_XML_KEY: &str = "s3_cors_xml";

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CorsRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub allowed_origins: Vec<String>,
    pub allowed_methods: Vec<String>,
    #[serde(default)]
    pub allowed_headers: Vec<String>,
    #[serde(default)]
    pub expose_headers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age_seconds: Option<u32>,
}

/// Reads the same configuration used by S3 preflight and object responses.
///
/// # Errors
/// Returns an error if the bucket is missing or the stored XML is invalid.
pub fn get_bucket_cors(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
) -> crate::error::Result<Vec<CorsRule>> {
    load_rules(storage, bucket)
}

/// Updates bucket CORS through the shared S3 metadata.
///
/// # Errors
/// Returns an error for invalid rules, missing buckets, or failed storage writes.
pub fn put_bucket_cors(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
    rules: &[CorsRule],
) -> crate::error::Result<()> {
    if rules.is_empty() || rules.len() > 100 {
        return Err(crate::error::Error::InvalidRequest(
            "CORS configuration requires between 1 and 100 rules".into(),
        ));
    }
    let mut xml =
        String::from(r#"<CORSConfiguration xmlns="http://s3.amazonaws.com/doc/2006-03-01/">"#);
    for rule in rules {
        if rule.allowed_origins.is_empty()
            || rule.allowed_methods.is_empty()
            || rule.allowed_methods.iter().any(|method| {
                !matches!(method.as_str(), "GET" | "PUT" | "HEAD" | "POST" | "DELETE")
            })
            || rule.allowed_origins.iter().any(|origin| {
                origin.is_empty()
                    || origin.matches('*').count() > 1
                    || http::HeaderValue::from_str(origin).is_err()
            })
            || rule.allowed_headers.iter().any(|header| {
                header.matches('*').count() > 1
                    || http::HeaderName::from_bytes(header.as_bytes()).is_err()
            })
            || rule
                .expose_headers
                .iter()
                .any(|header| http::HeaderName::from_bytes(header.as_bytes()).is_err())
            || rule
                .id
                .as_ref()
                .is_some_and(|id| id.len() > 255 || id.chars().any(char::is_control))
        {
            return Err(crate::error::Error::InvalidRequest(
                "Invalid CORS rule".into(),
            ));
        }
        xml.push_str("<CORSRule>");
        let fields = [
            ("ID", rule.id.as_slice()),
            ("AllowedOrigin", rule.allowed_origins.as_slice()),
            ("AllowedMethod", rule.allowed_methods.as_slice()),
            ("AllowedHeader", rule.allowed_headers.as_slice()),
            ("ExposeHeader", rule.expose_headers.as_slice()),
        ];
        for (tag, values) in fields {
            for value in values {
                let escaped = quick_xml::escape::escape(value);
                let _ = write!(xml, "<{tag}>{escaped}</{tag}>");
            }
        }
        if let Some(age) = rule.max_age_seconds {
            let _ = write!(xml, "<MaxAgeSeconds>{age}</MaxAgeSeconds>");
        }
        xml.push_str("</CORSRule>");
    }
    xml.push_str("</CORSConfiguration>");
    super::bucket::helpers::with_bucket_metadata(storage, bucket, |metadata| {
        metadata.insert(S3_CORS_XML_KEY.to_string(), xml);
    })?;
    Ok(())
}

/// Removes bucket CORS through the shared S3 metadata.
///
/// # Errors
/// Returns an error if the bucket is missing or storage fails.
pub fn delete_bucket_cors(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
) -> crate::error::Result<()> {
    super::bucket::helpers::with_bucket_metadata(storage, bucket, |metadata| {
        metadata.remove(S3_CORS_XML_KEY);
    })?;
    Ok(())
}

pub(super) fn is_preflight(req: &Request) -> bool {
    req.method() == http::Method::OPTIONS
        && req.header("origin").is_some()
        && req.header("access-control-request-method").is_some()
}

pub(super) fn apply_actual_request_headers(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
    req: &Request,
    builder: ResponseBuilder,
) -> ResponseBuilder {
    let Some(origin) = req.header("origin") else {
        return builder;
    };

    let Some((rule, allow_origin)) =
        matching_rule(storage, bucket, origin, req.method().as_str(), None)
    else {
        return builder;
    };

    apply_rule_headers(builder, &rule, &allow_origin, None, false)
}

pub(super) fn apply_actual_request_headers_from_xml(
    req: &Request,
    builder: ResponseBuilder,
    cors_xml: &str,
) -> ResponseBuilder {
    let Some(origin) = req.header("origin") else {
        return builder;
    };

    let Some((rule, allow_origin)) =
        matching_rule_from_xml(cors_xml, origin, req.method().as_str(), None)
    else {
        return builder;
    };

    apply_rule_headers(builder, &rule, &allow_origin, None, false)
}

pub(super) fn preflight_response(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
    req: &Request,
    req_id: &str,
) -> Response<Body> {
    let Some(origin) = req.header("origin") else {
        return ResponseBuilder::new(StatusCode::FORBIDDEN)
            .header("x-amz-request-id", req_id)
            .empty();
    };
    let Some(requested_method) = req.header("access-control-request-method") else {
        return ResponseBuilder::new(StatusCode::FORBIDDEN)
            .header("x-amz-request-id", req_id)
            .empty();
    };
    let requested_headers = req.header("access-control-request-headers");

    let Some((rule, allow_origin)) =
        matching_rule(storage, bucket, origin, requested_method, requested_headers)
    else {
        return ResponseBuilder::new(StatusCode::FORBIDDEN)
            .header("x-amz-request-id", req_id)
            .empty();
    };

    apply_rule_headers(
        ResponseBuilder::new(StatusCode::OK).header("x-amz-request-id", req_id),
        &rule,
        &allow_origin,
        requested_headers,
        true,
    )
    .empty()
}

fn apply_rule_headers(
    mut builder: ResponseBuilder,
    rule: &CorsRule,
    allow_origin: &str,
    requested_headers: Option<&str>,
    preflight: bool,
) -> ResponseBuilder {
    builder = builder.header("Access-Control-Allow-Origin", allow_origin);
    if allow_origin != "*" {
        builder = builder.header("Vary", "Origin");
    }

    if preflight {
        builder = builder.header(
            "Access-Control-Allow-Methods",
            &rule.allowed_methods.join(", "),
        );
        if let Some(headers) = requested_headers.filter(|value| !value.trim().is_empty()) {
            builder = builder.header("Access-Control-Allow-Headers", headers);
        } else if !rule.allowed_headers.is_empty() {
            builder = builder.header(
                "Access-Control-Allow-Headers",
                &rule.allowed_headers.join(", "),
            );
        }
        if let Some(max_age) = rule.max_age_seconds {
            builder = builder.header("Access-Control-Max-Age", &max_age.to_string());
        }
    } else if !rule.expose_headers.is_empty() {
        builder = builder.header(
            "Access-Control-Expose-Headers",
            &rule.expose_headers.join(", "),
        );
    }

    builder
}

fn matching_rule(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
    origin: &str,
    method: &str,
    requested_headers: Option<&str>,
) -> Option<(CorsRule, String)> {
    let rules = load_rules(storage, bucket).ok()?;

    for rule in rules {
        let Some(allow_origin) = allowed_origin(&rule, origin) else {
            continue;
        };
        if !allows_method(&rule, method) {
            continue;
        }
        if !allows_headers(&rule, requested_headers) {
            continue;
        }
        return Some((rule, allow_origin.to_string()));
    }

    None
}

fn matching_rule_from_xml(
    cors_xml: &str,
    origin: &str,
    method: &str,
    requested_headers: Option<&str>,
) -> Option<(CorsRule, String)> {
    let rules = parse_cors_rules(cors_xml).ok()?;

    for rule in rules {
        let Some(allow_origin) = allowed_origin(&rule, origin) else {
            continue;
        };
        if !allows_method(&rule, method) {
            continue;
        }
        if !allows_headers(&rule, requested_headers) {
            continue;
        }
        return Some((rule, allow_origin.to_string()));
    }

    None
}

fn allowed_origin<'a>(rule: &CorsRule, origin: &'a str) -> Option<&'a str> {
    if rule.allowed_origins.iter().any(|value| value == "*") {
        return Some("*");
    }

    rule.allowed_origins
        .iter()
        .find(|value| wildcard_matches(value, origin))
        .map(|_| origin)
}

fn allows_method(rule: &CorsRule, method: &str) -> bool {
    rule.allowed_methods.iter().any(|value| {
        value.eq_ignore_ascii_case(method)
            || (method.eq_ignore_ascii_case("HEAD") && value.eq_ignore_ascii_case("GET"))
    })
}

fn allows_headers(rule: &CorsRule, requested_headers: Option<&str>) -> bool {
    let Some(requested_headers) = requested_headers else {
        return true;
    };
    if requested_headers.trim().is_empty() {
        return true;
    }
    if rule.allowed_headers.iter().any(|value| value == "*") {
        return true;
    }

    requested_headers.split(',').all(|header| {
        let header = header.trim();
        !header.is_empty()
            && rule
                .allowed_headers
                .iter()
                .any(|allowed| wildcard_matches(allowed, header))
    })
}

fn wildcard_matches(pattern: &str, value: &str) -> bool {
    let Some((prefix, suffix)) = pattern.split_once('*') else {
        return pattern.eq_ignore_ascii_case(value);
    };
    value.len() >= prefix.len() + suffix.len()
        && value
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        && value
            .get(value.len() - suffix.len()..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

fn load_rules(
    storage: &(impl BucketStore + ?Sized),
    bucket: &str,
) -> Result<Vec<CorsRule>, crate::error::Error> {
    let bucket = bucket_service::get_bucket(storage, bucket)?;
    let Some(xml) = bucket.metadata.get(S3_CORS_XML_KEY) else {
        return Ok(Vec::new());
    };
    parse_cors_rules(xml)
}

fn parse_cors_rules(xml: &str) -> crate::error::Result<Vec<CorsRule>> {
    let xml_error = |error: quick_xml::Error| {
        crate::error::Error::InvalidRequest(format!("Invalid CORS XML: {error}"))
    };
    let mut reader = Reader::from_str(xml);
    let mut rules = Vec::new();
    let mut current = None::<CorsRule>;
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(event) if event.name().as_ref() == "CORSRule" => {
                current = Some(CorsRule::default());
            }
            Event::Start(event) => {
                let Some(rule) = current.as_mut() else {
                    continue;
                };
                let tag = event.name();
                if !matches!(
                    tag.as_ref(),
                    "ID" | "AllowedOrigin"
                        | "AllowedMethod"
                        | "AllowedHeader"
                        | "ExposeHeader"
                        | "MaxAgeSeconds"
                ) {
                    continue;
                }
                let raw = reader.read_text(tag).map_err(xml_error)?;
                let value = unescape(raw.as_ref().trim())
                    .map_err(|error| crate::error::Error::InvalidRequest(error.to_string()))?
                    .into_owned();
                match tag.as_ref() {
                    "ID" => rule.id = Some(value),
                    "AllowedOrigin" => rule.allowed_origins.push(value),
                    "AllowedMethod" => rule.allowed_methods.push(value),
                    "AllowedHeader" => rule.allowed_headers.push(value),
                    "ExposeHeader" => rule.expose_headers.push(value),
                    "MaxAgeSeconds" => rule.max_age_seconds = value.parse().ok(),
                    _ => {}
                }
            }
            Event::End(event) if event.name().as_ref() == "CORSRule" => {
                if let Some(rule) = current.take() {
                    rules.push(rule);
                }
            }
            Event::Eof => return Ok(rules),
            _ => {}
        }
    }
}
