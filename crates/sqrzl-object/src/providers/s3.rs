use super::ProviderAdapter;
use crate::auth::AuthConfig;
use crate::body::Body;
use crate::server::{
    handle_routed_s3_request, RequestExt as Request, ResponseBuilder, RouteMatch, Router,
};
use crate::storage::Storage;
use http::{HeaderMap, Method, StatusCode, Uri};
use hyper::Response;
use sqrzl_core::aws_xml::payload_too_large_response;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub struct S3Adapter {
    path_style_only: bool,
}

pub(crate) fn incomplete_body_response() -> Response<Body> {
    let req_id = crate::utils::headers::generate_request_id();
    let host_id = crate::utils::headers::generate_request_id();
    let body = crate::utils::xml::error_xml_with_host_id(
        "IncompleteBody",
        "The request body did not contain the declared number of bytes.",
        &req_id,
        &host_id,
    );
    ResponseBuilder::new(StatusCode::BAD_REQUEST)
        .content_type("application/xml; charset=utf-8")
        .header("x-amz-request-id", &req_id)
        .header("x-amz-id-2", &host_id)
        .body(body.into_bytes())
        .build()
}

impl Default for S3Adapter {
    fn default() -> Self {
        Self::new()
    }
}

impl S3Adapter {
    #[must_use]
    pub fn new() -> Self {
        Self::with_path_style_only(false)
    }

    pub(crate) fn with_path_style_only(path_style_only: bool) -> Self {
        Self { path_style_only }
    }

    fn route(&self, req: &Request) -> RouteMatch {
        Router::route_from_parts(
            req.method(),
            req.path(),
            req.host().filter(|_| !self.path_style_only),
        )
    }
}

impl ProviderAdapter for S3Adapter {
    fn name(&self) -> &'static str {
        "s3"
    }

    fn matches(&self, _req: &Request) -> bool {
        true
    }

    fn matches_request_head(&self, _method: &Method, _uri: &Uri, _headers: &HeaderMap) -> bool {
        true
    }

    fn render_payload_too_large(
        &self,
        _method: &Method,
        _uri: &Uri,
        _headers: &HeaderMap,
        max_request_bytes: usize,
    ) -> Response<Body> {
        payload_too_large_response(max_request_bytes)
    }

    fn validate_request_framing(&self, req: &Request) -> Option<Response<Body>> {
        let object_put = matches!(self.route(req), RouteMatch::ObjectPut(_, _))
            && req.header("x-amz-copy-source").is_none()
            && ![
                "acl",
                "legal-hold",
                "retention",
                "tagging",
                "uploadId",
                "uploads",
                "versionId",
            ]
            .into_iter()
            .any(|name| req.has_query_param(name));
        // A streamed body always leaves `req.body` empty (its bytes are on
        // disk at `spooled_body` instead), so "empty" here must consult the
        // spooled length rather than `req.body` directly, or a
        // chunked-transfer PUT with no Content-Length header would be
        // misreported as missing its body.
        let body_is_empty = req
            .spooled_body
            .as_ref()
            .map_or_else(|| req.body.is_empty(), |spooled| spooled.len == 0);
        if object_put && body_is_empty && req.header("content-length").is_none() {
            let req_id = crate::utils::headers::generate_request_id();
            let host_id = crate::utils::headers::generate_request_id();
            let body = crate::utils::xml::error_xml_with_host_id(
                "MissingContentLength",
                "You must provide the Content-Length HTTP header.",
                &req_id,
                &host_id,
            );
            return Some(
                ResponseBuilder::new(StatusCode::LENGTH_REQUIRED)
                    .content_type("application/xml; charset=utf-8")
                    .header("x-amz-request-id", &req_id)
                    .header("x-amz-id-2", &host_id)
                    .body(body.into_bytes())
                    .build(),
            );
        }
        super::content_length_mismatch(req).then(incomplete_body_response)
    }

    fn handle<'a>(
        &'a self,
        storage: Arc<dyn Storage>,
        auth_config: Arc<AuthConfig>,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<Response<Body>, String>> + Send + 'a>> {
        Box::pin(async move {
            let route = self.route(&req);
            handle_routed_s3_request(storage, auth_config, req, route).await
        })
    }
}

pub(super) fn failpoint_target<'a>(
    req: &Request,
    route: &'a RouteMatch,
) -> Option<sqrzl_core::failpoints::Target<'a>> {
    use RouteMatch::{
        BucketDelete, BucketGet, BucketHead, BucketPost, BucketPut, InvalidObjectPath, ListBuckets,
        NotFound, ObjectDelete, ObjectGet, ObjectHead, ObjectPost, ObjectPut,
    };
    let (bucket, key) = match route {
        ListBuckets => (None, None),
        BucketGet(bucket) | BucketPut(bucket) | BucketDelete(bucket) | BucketHead(bucket)
        | BucketPost(bucket) => (Some(bucket.as_str()), None),
        ObjectGet(bucket, key)
        | ObjectPut(bucket, key)
        | ObjectDelete(bucket, key)
        | ObjectHead(bucket, key)
        | ObjectPost(bucket, key) => (Some(bucket.as_str()), Some(key.as_str())),
        InvalidObjectPath | NotFound => return None,
    };
    Some(sqrzl_core::failpoints::Target {
        provider: sqrzl_core::failpoints::Provider::S3,
        operation: failpoint_operation(req, route),
        bucket,
        key,
        recipients: &[],
        mutation: matches!(*req.method(), Method::PUT | Method::POST | Method::DELETE),
    })
}

fn failpoint_operation(req: &Request, route: &RouteMatch) -> Option<&'static str> {
    let query = |name| req.has_query_param(name);
    let object_subresource = [
        "acl",
        "attributes",
        "legal-hold",
        "retention",
        "tagging",
        "torrent",
    ]
    .into_iter()
    .any(query);
    let bucket_subresource = [
        "acl",
        "lifecycle",
        "location",
        "object-lock",
        "policy",
        "requestPayment",
        "tagging",
        "versioning",
        "website",
    ]
    .into_iter()
    .any(query);
    Some(match route {
        RouteMatch::ListBuckets => "ListBuckets",
        RouteMatch::BucketGet(_) if query("cors") => "GetBucketCors",
        RouteMatch::BucketGet(_) if query("versions") => "ListObjectVersions",
        RouteMatch::BucketGet(_) if query("uploads") => "ListMultipartUploads",
        RouteMatch::BucketGet(_) if bucket_subresource => return None,
        RouteMatch::BucketGet(_) if req.query_param("list-type") == Some("2") => "ListObjectsV2",
        RouteMatch::BucketGet(_) => "ListObjects",
        RouteMatch::BucketPut(_) if query("cors") => "PutBucketCors",
        RouteMatch::BucketPut(_) if !bucket_subresource => "CreateBucket",
        RouteMatch::BucketDelete(_) if query("cors") => "DeleteBucketCors",
        RouteMatch::BucketDelete(_) if !bucket_subresource => "DeleteBucket",
        RouteMatch::BucketHead(_) => "HeadBucket",
        RouteMatch::BucketPost(_) if query("delete") => "DeleteObjects",
        RouteMatch::BucketPost(_) => "PostObject",
        RouteMatch::ObjectGet(..) if query("uploadId") => "ListParts",
        RouteMatch::ObjectGet(..) if !object_subresource => "GetObject",
        RouteMatch::ObjectPut(..) => {
            let copy = req.header("x-amz-copy-source").is_some();
            match (query("uploadId"), copy) {
                (true, true) => "UploadPartCopy",
                (true, false) => "UploadPart",
                (false, true) => "CopyObject",
                (false, false) if !object_subresource => "PutObject",
                (false, false) => return None,
            }
        }
        RouteMatch::ObjectDelete(..) if query("uploadId") => "AbortMultipartUpload",
        RouteMatch::ObjectDelete(..) if !object_subresource => "DeleteObject",
        RouteMatch::ObjectHead(..) => "HeadObject",
        RouteMatch::ObjectPost(..) if query("uploads") => "CreateMultipartUpload",
        RouteMatch::ObjectPost(..) if query("uploadId") => "CompleteMultipartUpload",
        _ => return None,
    })
}

pub(super) fn failpoint_error(status: StatusCode, name: &'static str) -> Response<Body> {
    let request_id = crate::utils::headers::generate_request_id();
    let host_id = crate::utils::headers::generate_request_id();
    let body = crate::utils::xml::error_xml_with_host_id(
        name,
        "Sqrzl deterministic failpoint",
        &request_id,
        &host_id,
    );
    ResponseBuilder::new(status)
        .content_type("application/xml; charset=utf-8")
        .header("x-amz-request-id", &request_id)
        .header("x-amz-id-2", &host_id)
        .body_str(&body)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::Full;
    use hyper::Request as HyperRequest;

    async fn request(uri: &str, headers: &[(&str, &str)]) -> Request {
        let mut builder = HyperRequest::builder().method("PUT").uri(uri);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        Request::from_hyper(
            builder
                .body(Full::new(bytes::Bytes::new()))
                .expect("request should build"),
        )
        .await
        .expect("request should parse")
    }

    #[tokio::test]
    async fn should_require_zero_length_framing_for_path_and_virtual_hosted_put_object() {
        let adapter = S3Adapter::new();
        let path_style = request("http://localhost/bucket/key", &[]).await;
        let virtual_hosted = request(
            "http://localhost/key",
            &[("host", "bucket.s3.amazonaws.com")],
        )
        .await;

        for request in [&path_style, &virtual_hosted] {
            let response = adapter
                .validate_request_framing(request)
                .expect("plain empty PutObject should require framing");
            assert_eq!(response.status(), StatusCode::LENGTH_REQUIRED);
        }
    }

    #[tokio::test]
    async fn should_not_treat_copy_or_object_subresources_as_plain_put_object_framing() {
        let adapter = S3Adapter::new();
        let cases = [
            request(
                "http://localhost/bucket/copied",
                &[("x-amz-copy-source", "/bucket/source")],
            )
            .await,
            request("http://localhost/bucket/key?acl", &[]).await,
            request("http://localhost/bucket/key?tagging", &[]).await,
            request("http://localhost/bucket/key?retention", &[]).await,
            request("http://localhost/bucket/key?legal-hold", &[]).await,
            request(
                "http://localhost/bucket/key?partNumber=1&uploadId=session",
                &[],
            )
            .await,
            request("http://localhost/bucket/key?versionId=version", &[]).await,
            request("http://localhost/bucket", &[]).await,
        ];

        for request in &cases {
            assert!(adapter.validate_request_framing(request).is_none());
        }
    }
}
