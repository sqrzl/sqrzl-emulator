use super::admin::pagination::{encode_object_next, parse_object_page_params, PageTokenKind};
use crate::body::Body;
use crate::error::{Error, Result};
use crate::mail::MailStore;
use crate::server::ResponseBuilder;
use crate::services::json_response;
use hyper::{Method, Request, Response, StatusCode};

const PREFIX: &str = "/admin/v1/sqs-queues/";

pub(super) fn matches_path(path: &str) -> bool {
    path.starts_with(PREFIX)
}

pub(super) fn handle_request<B>(
    mail: &dyn MailStore,
    request: &Request<B>,
) -> Result<Response<Body>> {
    let path = request.uri().path();
    let raw_name = path
        .strip_prefix(PREFIX)
        .and_then(|rest| rest.strip_suffix("/messages"))
        .ok_or_else(|| Error::RouteNotFound(path.into()))?;
    let name = urlencoding::decode(raw_name)
        .map_err(|_| Error::InvalidRequest("Invalid queue path".into()))?;
    sqrzl_messaging::mail::queues::validate_name(&name)?;
    match *request.method() {
        Method::GET => {
            let page = parse_object_page_params(
                request.uri().query().unwrap_or_default(),
                PageTokenKind::SqsMessages,
            )?;
            let after = page
                .next
                .as_deref()
                .map(|cursor| {
                    cursor
                        .strip_prefix(name.as_ref())
                        .and_then(|rest| rest.strip_prefix('/'))
                        .and_then(|id| uuid::Uuid::parse_str(id).ok())
                        .ok_or_else(|| Error::InvalidRequest("Invalid queue message cursor".into()))
                })
                .transpose()?;
            let limit = page.limit.min(100);
            let mut items = tokio::task::block_in_place(|| {
                mail.ses_queues()?.inspect(&name, after, limit + 1)
            })?;
            let next = if items.len() > limit {
                items.pop();
                items.last().map(|message| format!("{name}/{}", message.id))
            } else {
                None
            };
            let now = chrono::Utc::now().timestamp_millis();
            let items: Vec<_> = items
                .into_iter()
                .map(|message| {
                    let state = if message.visible_at_ms > now {
                        "in_flight"
                    } else {
                        "waiting"
                    };
                    serde_json::json!({
                        "id": message.id,
                        "body": message.body,
                        "receive_count": message.receive_count,
                        "visible_at_ms": message.visible_at_ms,
                        "state": state
                    })
                })
                .collect();
            Ok(json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "items": items,
                    "next": encode_object_next(next, PageTokenKind::SqsMessages)
                }),
            ))
        }
        Method::DELETE => {
            tokio::task::block_in_place(|| mail.ses_queues()?.purge(&name))?;
            Ok(ResponseBuilder::new(StatusCode::NO_CONTENT).build())
        }
        _ => Err(Error::MethodNotAllowed(format!(
            "{} {path}",
            request.method()
        ))),
    }
}
