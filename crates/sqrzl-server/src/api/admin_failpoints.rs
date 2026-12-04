use crate::body::Body;
use crate::error::{Error, Result};
use crate::services::json_response;
use hyper::{Method, Request, Response, StatusCode};
use sqrzl_core::failpoints::{Failpoints, Rule};

const ROOT: &str = "/admin/v1/failpoints";

pub(super) fn matches_path(path: &str) -> bool {
    path == ROOT
        || path
            .strip_prefix(ROOT)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub(super) async fn handle_request<B>(
    failpoints: &Failpoints,
    req: Request<B>,
) -> Result<Response<Body>>
where
    B: hyper::body::Body<Data = bytes::Bytes> + Send + 'static,
    B::Error: std::fmt::Display,
{
    let path = req.uri().path().strip_prefix(ROOT).unwrap_or_default();
    match (req.method(), path) {
        (&Method::POST, "") => {
            let rule: Rule = super::admin::read_json(req).await?;
            Ok(json_response(StatusCode::CREATED, &failpoints.arm(rule)?))
        }
        (&Method::GET, "") => Ok(json_response(
            StatusCode::OK,
            &serde_json::json!({
                "items": failpoints.list()
            }),
        )),
        (&Method::GET, "/history") => Ok(json_response(
            StatusCode::OK,
            &serde_json::json!({
                "items": failpoints.history()
            }),
        )),
        (&Method::DELETE, rest) => {
            let id = if rest.is_empty() {
                None
            } else {
                Some(
                    uuid::Uuid::parse_str(rest.trim_start_matches('/'))
                        .map_err(|_| Error::InvalidRequest("Invalid failpoint ID".into()))?,
                )
            };
            failpoints.clear(id);
            Ok(crate::server::ResponseBuilder::new(StatusCode::NO_CONTENT).build())
        }
        _ => Err(Error::MethodNotAllowed(format!(
            "{} {}",
            req.method(),
            req.uri().path()
        ))),
    }
}
