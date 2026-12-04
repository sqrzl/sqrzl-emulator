use crate::auth::AuthConfig;
use crate::body::Body;
use crate::server::RequestExt as Request;
use crate::storage::Storage;
use http::{HeaderMap, Method, Uri};
use hyper::Response;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, Weak};

mod azure;
mod faults;
mod gcs;
mod oci;
mod s3;
mod state;

pub use azure::AzureBlobAdapter;
pub use gcs::GcsAdapter;
pub use oci::OciAdapter;
pub use s3::S3Adapter;
use sqrzl_core::aws_xml::payload_too_large_response;

static DATA_PROTECTION_ACTIVATION_LOCKS: OnceLock<Mutex<HashMap<String, Weak<Mutex<()>>>>> =
    OnceLock::new();

pub use crate::lifecycle::azure_object_protection_active;

/// Returns the process-wide activation lock for one provider-shared bucket namespace.
///
/// Provider adapters must hold this lock from their final foreign-owner check through
/// every persistent marker and metadata write that activates a data-protection mode.
/// This prevents two front doors from both successfully claiming the same namespace.
pub(crate) fn data_protection_activation_lock(bucket: &str) -> Result<Arc<Mutex<()>>, String> {
    let locks = DATA_PROTECTION_ACTIVATION_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut locks = locks
        .lock()
        .map_err(|_| "Failed to lock data-protection activation registry".to_string())?;
    locks.retain(|_, lock| lock.strong_count() > 0);
    if let Some(lock) = locks.get(bucket).and_then(Weak::upgrade) {
        return Ok(lock);
    }
    let lock = Arc::new(Mutex::new(()));
    locks.insert(bucket.to_string(), Arc::downgrade(&lock));
    Ok(lock)
}

/// Read a coherent snapshot without allocating more than `limit` payload bytes.
/// Oversized snapshots carry metadata only (or a bounded prefix); callers must
/// reject their size before using the payload.
///
/// # Errors
/// Propagates storage errors when metadata or the bounded range cannot be read.
pub fn bounded_copy_source(
    storage: &dyn Storage,
    bucket: &str,
    key: &str,
    limit: u64,
) -> crate::error::Result<crate::models::Object> {
    let metadata = storage.get_object_metadata(bucket, key)?;
    if metadata.size == 0 || metadata.size > limit {
        return Ok(metadata);
    }
    match storage.get_object_range(bucket, key, 0, Some(limit - 1)) {
        Ok((mut snapshot, data)) => {
            snapshot.data = data;
            Ok(snapshot)
        }
        Err(error @ crate::error::Error::InvalidRequest(_)) => {
            // A concurrent replacement may have made the object empty, which
            // cannot be addressed by an HTTP-style inclusive byte range.
            let current = storage.get_object_metadata(bucket, key)?;
            if current.size == 0 {
                Ok(current)
            } else {
                Err(error)
            }
        }
        Err(error) => Err(error),
    }
}

pub trait ProviderAdapter: Send + Sync {
    fn name(&self) -> &'static str;
    fn matches(&self, req: &Request) -> bool;
    fn matches_request_head(&self, _method: &Method, _uri: &Uri, _headers: &HeaderMap) -> bool {
        false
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
    fn render_incomplete_body(
        &self,
        _method: &Method,
        _uri: &Uri,
        _headers: &HeaderMap,
    ) -> Response<Body> {
        s3::incomplete_body_response()
    }
    fn validate_request_framing(&self, _req: &Request) -> Option<Response<Body>> {
        None
    }
    fn handle<'a>(
        &'a self,
        storage: Arc<dyn Storage>,
        auth_config: Arc<AuthConfig>,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<Response<Body>, String>> + Send + 'a>>;
}

pub struct AdapterRegistry {
    adapters: Vec<Arc<dyn ProviderAdapter>>,
    s3_path_style_only: bool,
}

impl Default for AdapterRegistry {
    fn default() -> Self {
        Self::with_s3_path_style_only(false)
    }
}

impl AdapterRegistry {
    #[must_use]
    pub fn with_s3_path_style_only(path_style_only: bool) -> Self {
        let mut registry = Self::new(vec![
            Arc::new(AzureBlobAdapter::default()),
            Arc::new(GcsAdapter::default()),
            Arc::new(OciAdapter),
            Arc::new(S3Adapter::with_path_style_only(path_style_only)),
        ]);
        registry.s3_path_style_only = path_style_only;
        registry
    }

    pub(crate) fn s3_route(
        &self,
        method: &Method,
        path: &str,
        host: Option<&str>,
    ) -> crate::server::RouteMatch {
        crate::server::Router::route_from_parts(
            method,
            path,
            host.filter(|_| !self.s3_path_style_only),
        )
    }

    #[must_use]
    pub fn new(adapters: Vec<Arc<dyn ProviderAdapter>>) -> Self {
        Self {
            adapters,
            s3_path_style_only: false,
        }
    }

    ///
    /// # Errors
    ///
    /// Returns an error when the underlying emulator operation fails.
    pub async fn handle(
        &self,
        storage: Arc<dyn Storage>,
        auth_config: Arc<AuthConfig>,
        req: Request,
    ) -> Result<Response<Body>, String> {
        for adapter in &self.adapters {
            if adapter.matches(&req) {
                if let Some(response) = adapter.validate_request_framing(&req) {
                    return Ok(response);
                }
                if let faults::Before::Respond(response) =
                    faults::before(&req, adapter.name()).await
                {
                    return Ok(response);
                }
                let armed = self.claim_s3_failpoint(adapter.name(), &req, &auth_config);
                if let Some(applied) = &armed {
                    if let Some(response) = applied.before(s3::failpoint_error).await {
                        return Ok(response);
                    }
                }
                let gate = storage.operation_gate();
                let owner = gate.lock().await;
                let response = adapter.handle(storage, auth_config, req.clone()).await?;
                drop(owner);
                return if let Some(applied) = armed {
                    Ok(applied.after(response).await)
                } else {
                    faults::after(&req, response).await
                };
            }
        }

        Err("No provider adapter matched the request".to_string())
    }

    fn claim_s3_failpoint(
        &self,
        provider: &str,
        req: &Request,
        config: &AuthConfig,
    ) -> Option<sqrzl_core::failpoints::Applied> {
        if provider != "s3"
            || req.method() == Method::OPTIONS
            || req.header(faults::HEADER).is_some()
        {
            return None;
        }
        if !config
            .runtime
            .failpoints
            .has_armed(sqrzl_core::failpoints::Provider::S3)
        {
            return None;
        }
        if config.enforce_auth
            && (req.header("authorization").is_none() && !req.has_query_param("X-Amz-Signature")
                || crate::server::verify_sigv4_signature(req, config).is_err())
        {
            return None;
        }
        let route = self.s3_route(req.method(), req.path(), req.host());
        config
            .runtime
            .failpoints
            .claim(&s3::failpoint_target(req, &route)?)
    }

    /// Name of the adapter that [`Self::handle`] would dispatch this
    /// request to, decided from the method/URI/headers alone (before any
    /// body is read) — the same precedence [`Self::render_payload_too_large`]
    /// and [`Self::render_incomplete_body`] use. `None` when no adapter's
    /// [`ProviderAdapter::matches_request_head`] recognizes it (some
    /// adapters only implement the body-aware [`ProviderAdapter::matches`]).
    pub fn resolve_by_head(
        &self,
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
    ) -> Option<&'static str> {
        self.adapters
            .iter()
            .find(|adapter| adapter.matches_request_head(method, uri, headers))
            .map(|adapter| adapter.name())
    }

    pub fn render_payload_too_large(
        &self,
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
        max_request_bytes: usize,
    ) -> Response<Body> {
        for adapter in &self.adapters {
            if adapter.matches_request_head(method, uri, headers) {
                return adapter.render_payload_too_large(method, uri, headers, max_request_bytes);
            }
        }

        payload_too_large_response(max_request_bytes)
    }

    pub fn render_incomplete_body(
        &self,
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
    ) -> Response<Body> {
        for adapter in &self.adapters {
            if adapter.matches_request_head(method, uri, headers) {
                return adapter.render_incomplete_body(method, uri, headers);
            }
        }

        s3::incomplete_body_response()
    }
}

pub(crate) fn content_length_mismatch(req: &Request) -> bool {
    let actual_len = req
        .spooled_body
        .as_ref()
        .map_or_else(|| req.body.len() as u64, |spooled| spooled.len);
    req.header("content-length")
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|declared| declared != actual_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::FilesystemStorage;
    use bytes::Bytes;
    use http::HeaderValue;
    use http_body_util::BodyExt;
    use hyper::Request as HyperRequest;

    #[derive(Clone, Copy, Debug)]
    enum ProtectionClaim {
        S3,
        Gcs,
        Azure,
    }

    async fn response_body(response: Response<Body>) -> String {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body should read")
            .to_bytes();
        String::from_utf8(bytes.to_vec()).expect("body should be utf8")
    }

    fn temp_storage() -> Arc<dyn Storage> {
        let directory =
            std::env::temp_dir().join(format!("sqrzl-protection-race-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).expect("temporary storage should be created");
        Arc::new(FilesystemStorage::new(directory))
    }

    fn auth_disabled() -> Arc<AuthConfig> {
        Arc::new(AuthConfig {
            access_key_id: None,
            secret_access_key: None,
            enforce_auth: false,
            admin_auth_disabled: false,
            blobs_path: "./blobs".to_string(),
            lifecycle_interval: std::time::Duration::from_hours(1),
            api_port: 9000,
            ui_port: 9001,
            max_request_bytes: crate::config::DEFAULT_SQRZL_MAX_REQUEST_BYTES,
            smtp_port: crate::config::DEFAULT_SQRZL_SMTP_PORT,
            runtime: std::sync::Arc::default(),
            vendor_credentials: crate::config::VendorCredentials::default(),
            mcp: crate::config::McpConfig::default(),
        })
    }

    async fn protection_claim_request(claim: ProtectionClaim, bucket: &str) -> Request {
        let request = match claim {
            ProtectionClaim::S3 => HyperRequest::builder()
                .method(Method::PUT)
                .uri(format!("http://localhost/{bucket}"))
                .header("content-length", "0")
                .header("x-amz-bucket-object-lock-enabled", "true")
                .body(Body::default())
                .expect("S3 request should build"),
            ProtectionClaim::Gcs => {
                let payload = serde_json::json!({
                    "name": bucket,
                    "softDeletePolicy": {"retentionDurationSeconds": "604800"}
                })
                .to_string();
                HyperRequest::builder()
                    .method(Method::POST)
                    .uri("http://localhost/storage/v1/b?project=test-project")
                    .header("host", "storage.googleapis.com")
                    .header("content-type", "application/json")
                    .header("content-length", payload.len().to_string())
                    .body(Body::from(payload))
                    .expect("GCS request should build")
            }
            ProtectionClaim::Azure => HyperRequest::builder()
                .method(Method::PUT)
                .uri(format!(
                    "http://localhost/devstoreaccount1/{bucket}?restype=container"
                ))
                .header("content-length", "0")
                .header("x-ms-version", "2023-11-03")
                .header("x-sqrzl-azure-versioning-enabled", "true")
                .body(Body::default())
                .expect("Azure request should build"),
        };
        Request::from_hyper(request)
            .await
            .expect("provider request should parse")
    }

    fn claim_succeeded(claim: ProtectionClaim, status: http::StatusCode) -> bool {
        match claim {
            ProtectionClaim::S3 | ProtectionClaim::Gcs => status == http::StatusCode::OK,
            ProtectionClaim::Azure => status == http::StatusCode::CREATED,
        }
    }

    fn claim_owns_bucket(claim: ProtectionClaim, metadata: &HashMap<String, String>) -> bool {
        let (key, expected) = match claim {
            ProtectionClaim::S3 => ("s3_object_lock_enabled", "true"),
            ProtectionClaim::Gcs => ("gcs_soft_delete_seconds", "604800"),
            ProtectionClaim::Azure => ("azure_versioning_enabled", "true"),
        };
        metadata.get(key).is_some_and(|value| value == expected)
    }

    async fn assert_native_conflict(claim: ProtectionClaim, response: Response<Body>) {
        assert_eq!(response.status(), http::StatusCode::CONFLICT, "{claim:?}");
        let body = response_body(response).await;
        let marker = match claim {
            ProtectionClaim::S3 => "BucketAlreadyOwnedByYou",
            ProtectionClaim::Gcs => "\"reason\":\"conflict\"",
            ProtectionClaim::Azure => "FeatureVersionMismatch",
        };
        assert!(
            body.contains(marker),
            "{claim:?} must return its native conflict envelope: {body}"
        );
    }

    async fn assert_serialized_protection_claims(left: ProtectionClaim, right: ProtectionClaim) {
        for iteration in 0..8 {
            let storage = temp_storage();
            let registry = Arc::new(AdapterRegistry::default());
            let bucket = format!(
                "protection-race-{iteration}-{}",
                &uuid::Uuid::new_v4().simple().to_string()[..8]
            );
            let left_request = protection_claim_request(left, &bucket).await;
            let right_request = protection_claim_request(right, &bucket).await;
            let start = Arc::new(tokio::sync::Barrier::new(3));

            let left_task = {
                let storage = storage.clone();
                let registry = registry.clone();
                let start = start.clone();
                tokio::spawn(async move {
                    start.wait().await;
                    registry
                        .handle(storage, auth_disabled(), left_request)
                        .await
                        .expect("left activation should respond")
                })
            };
            let right_task = {
                let storage = storage.clone();
                let registry = registry.clone();
                let start = start.clone();
                tokio::spawn(async move {
                    start.wait().await;
                    registry
                        .handle(storage, auth_disabled(), right_request)
                        .await
                        .expect("right activation should respond")
                })
            };

            start.wait().await;
            let left_response = left_task.await.expect("left task should complete");
            let right_response = right_task.await.expect("right task should complete");
            let left_won = claim_succeeded(left, left_response.status());
            let right_won = claim_succeeded(right, right_response.status());
            assert_ne!(left_won, right_won, "exactly one provider must activate");
            if left_won {
                assert_native_conflict(right, right_response).await;
            } else {
                assert_native_conflict(left, left_response).await;
            }

            let metadata = storage.get_bucket(&bucket).unwrap().metadata;
            let owner_count = [
                ProtectionClaim::S3,
                ProtectionClaim::Gcs,
                ProtectionClaim::Azure,
            ]
            .into_iter()
            .filter(|claim| claim_owns_bucket(*claim, &metadata))
            .count();
            assert_eq!(owner_count, 1, "bucket metadata must have one owner");
            assert_eq!(claim_owns_bucket(left, &metadata), left_won);
            assert_eq!(claim_owns_bucket(right, &metadata), right_won);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_render_azure_payload_too_large_from_request_head() {
        let registry = AdapterRegistry::default();
        let mut headers = HeaderMap::new();
        headers.insert("x-ms-version", HeaderValue::from_static("2023-11-03"));
        let uri = Uri::from_static("http://localhost/devstoreaccount1/container/blob");

        let response = registry.render_payload_too_large(&Method::PUT, &uri, &headers, 12);

        assert_eq!(response.status(), http::StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            response
                .headers()
                .get("x-ms-error-code")
                .and_then(|value| value.to_str().ok()),
            Some("RequestBodyTooLarge")
        );
        assert!(response_body(response)
            .await
            .contains("RequestBodyTooLarge"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_render_gcs_payload_too_large_from_request_head() {
        let registry = AdapterRegistry::default();
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("storage.googleapis.com"));
        let uri = Uri::from_static("http://storage.googleapis.com/bucket/object");

        let response = registry.render_payload_too_large(&Method::PUT, &uri, &headers, 12);

        assert_eq!(response.status(), http::StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            response
                .headers()
                .get("content-type")
                .and_then(|value| value.to_str().ok()),
            Some("application/xml")
        );
        assert!(response_body(response).await.contains("EntityTooLarge"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_render_oci_payload_too_large_from_request_head() {
        let registry = AdapterRegistry::default();
        let headers = HeaderMap::new();
        let uri = Uri::from_static("http://localhost/n/namespace/b/bucket/o/object");

        let response = registry.render_payload_too_large(&Method::PUT, &uri, &headers, 12);

        assert_eq!(response.status(), http::StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            response
                .headers()
                .get("content-type")
                .and_then(|value| value.to_str().ok()),
            Some("application/json")
        );
        assert!(response_body(response).await.contains("PayloadTooLarge"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_render_s3_payload_too_large_as_fallback() {
        let registry = AdapterRegistry::default();
        let headers = HeaderMap::new();
        let uri = Uri::from_static("http://localhost/bucket/key");

        let response = registry.render_payload_too_large(&Method::PUT, &uri, &headers, 12);

        assert_eq!(response.status(), http::StatusCode::PAYLOAD_TOO_LARGE);
        assert!(response.headers().contains_key("x-amz-request-id"));
        assert!(response_body(response).await.contains("EntityTooLarge"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_route_local_gcs_resumable_session_uris_back_to_gcs() {
        // Arrange
        let directory = std::env::temp_dir().join(format!(
            "sqrzl-gcs-registry-resumable-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).expect("temporary storage should be created");
        let storage: Arc<dyn Storage> = Arc::new(FilesystemStorage::new(directory));
        storage
            .create_bucket("resumable-local".to_string())
            .expect("test bucket should be created");
        let registry = AdapterRegistry::default();
        let auth = Arc::new(AuthConfig {
            access_key_id: None,
            secret_access_key: None,
            enforce_auth: false,
            admin_auth_disabled: false,
            blobs_path: "./blobs".to_string(),
            lifecycle_interval: std::time::Duration::from_hours(1),
            api_port: 9000,
            ui_port: 9001,
            max_request_bytes: crate::config::DEFAULT_SQRZL_MAX_REQUEST_BYTES,
            smtp_port: crate::config::DEFAULT_SQRZL_SMTP_PORT,
            runtime: std::sync::Arc::default(),
            vendor_credentials: crate::config::VendorCredentials::default(),
            mcp: crate::config::McpConfig::default(),
        });
        let initiate = Request::from_hyper(
            HyperRequest::builder()
                .method(Method::POST)
                .uri("http://localhost/upload/storage/v1/b/resumable-local/o?uploadType=resumable&name=object.txt")
                .header("content-length", "0")
                .body(Body::default())
                .expect("initiation request should build"),
        )
        .await
        .expect("initiation request should parse");
        let initiated = registry
            .handle(storage.clone(), auth.clone(), initiate)
            .await
            .expect("initiation should route to GCS");
        let location = initiated
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .expect("session location should exist")
            .to_string();
        let complete = Request::from_hyper(
            HyperRequest::builder()
                .method(Method::PUT)
                .uri(location)
                .header("content-length", "7")
                .body(Body::from(Bytes::from_static(b"payload")))
                .expect("completion request should build"),
        )
        .await
        .expect("completion request should parse");

        // Act
        let completed = registry
            .handle(storage.clone(), auth, complete)
            .await
            .expect("local session URI should route to GCS");

        // Assert
        assert_eq!(completed.status(), http::StatusCode::OK);
        assert_eq!(
            storage
                .get_object("resumable-local", "object.txt")
                .expect("completed object should exist")
                .data,
            b"payload"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_serialize_conflicting_azure_and_s3_protection_creation() {
        assert_serialized_protection_claims(ProtectionClaim::Azure, ProtectionClaim::S3).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn should_serialize_conflicting_azure_and_gcs_protection_creation() {
        assert_serialized_protection_claims(ProtectionClaim::Azure, ProtectionClaim::Gcs).await;
    }
}
