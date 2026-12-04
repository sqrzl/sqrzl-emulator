//! Centralized configuration management for the Sqrzl Emulator.
//!
//! This module is the single source of truth for all environment variables
//! and configuration options. All other modules should use the types and
//! functions exported from this module rather than accessing env vars directly.

use base64::Engine as _;
use std::env;
use std::time::Duration;

// Environment variable names
const ENV_SQRZL_ACCESS_KEY_ID: &str = "SQRZL_ACCESS_KEY_ID";
const ENV_SQRZL_SECRET_ACCESS_KEY: &str = "SQRZL_SECRET_ACCESS_KEY";
const ENV_SQRZL_BLOBS_PATH: &str = "SQRZL_BLOBS_PATH";
const ENV_SQRZL_LIFECYCLE_HOURS: &str = "SQRZL_LIFECYCLE_HOURS";
const ENV_SQRZL_API_PORT: &str = "SQRZL_API_PORT";
const ENV_SQRZL_UI_PORT: &str = "SQRZL_UI_PORT";
const ENV_SQRZL_ADMIN_AUTH_DISABLED: &str = "SQRZL_ADMIN_AUTH_DISABLED";
const ENV_SQRZL_MAX_REQUEST_BYTES: &str = "SQRZL_MAX_REQUEST_BYTES";
const ENV_SQRZL_BUCKET_LIST: &str = "SQRZL_BUCKET_LIST";
const ENV_SQRZL_LOG_FORMAT: &str = "SQRZL_LOG_FORMAT";
const ENV_SQRZL_SMTP_PORT: &str = "SQRZL_SMTP_PORT";
const ENV_SQRZL_MCP_AUTH_ENABLED: &str = "SQRZL_MCP_AUTH_ENABLED";
const ENV_SQRZL_MCP_RESOURCE_URL: &str = "SQRZL_MCP_RESOURCE_URL";
const ENV_SQRZL_MCP_AUTHORIZATION_SERVER: &str = "SQRZL_MCP_AUTHORIZATION_SERVER";
const ENV_SQRZL_MCP_ISSUER: &str = "SQRZL_MCP_ISSUER";
const ENV_SQRZL_MCP_AUDIENCE: &str = "SQRZL_MCP_AUDIENCE";
const ENV_SQRZL_MCP_JWKS_URL: &str = "SQRZL_MCP_JWKS_URL";
const ENV_SQRZL_MCP_ALLOWED_HOSTS: &str = "SQRZL_MCP_ALLOWED_HOSTS";
const ENV_SQRZL_MCP_ALLOWED_ORIGINS: &str = "SQRZL_MCP_ALLOWED_ORIGINS";
const ENV_AZURE_ACCOUNT: &str = "AZURE_ACCOUNT";
const ENV_AZURE_ACCOUNT_KEY: &str = "AZURE_ACCOUNT_KEY";
const ENV_GCS_HMAC_ACCESS_ID: &str = "GCS_HMAC_ACCESS_ID";
const ENV_GCS_HMAC_SECRET: &str = "GCS_HMAC_SECRET";
const ENV_OCI_TENANCY_OCID: &str = "OCI_TENANCY_OCID";
const ENV_OCI_USER_OCID: &str = "OCI_USER_OCID";
const ENV_OCI_KEY_FINGERPRINT: &str = "OCI_KEY_FINGERPRINT";
const ENV_OCI_PUBLIC_KEY_PATH: &str = "OCI_PUBLIC_KEY_PATH";

// Default values
const DEFAULT_SQRZL_BLOBS_PATH: &str = "./blobs";
const DEFAULT_SQRZL_LIFECYCLE_HOURS: u64 = 1;
const DEFAULT_SQRZL_API_PORT: u16 = 9000;
const DEFAULT_SQRZL_UI_PORT: u16 = 9001;
pub const DEFAULT_SQRZL_MAX_REQUEST_BYTES: usize = 128 * 1024 * 1024;
/// Default SMTP capture port. Not 25, since that requires elevated privileges
/// on most hosts and this emulator targets local dev/CI, not a production MTA.
pub const DEFAULT_SQRZL_SMTP_PORT: u16 = 2525;

/// Logging format for tracing output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    /// Human-readable text logs.
    Text,
    /// Structured JSON logs.
    Json,
}

/// Provider-native resource settings and authentication overrides. These use each
/// vendor name directly rather than the emulator's `SQRZL_` prefix.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VendorCredentials {
    pub azure_account: Option<String>,
    pub azure_account_key: Option<String>,
    pub gcs_hmac_access_id: Option<String>,
    pub gcs_hmac_secret: Option<String>,
    pub oci_tenancy_ocid: Option<String>,
    pub oci_user_ocid: Option<String>,
    pub oci_key_fingerprint: Option<String>,
    pub oci_public_key_path: Option<String>,
    pub sendgrid_api_key: Option<String>,
    pub acs_connection_string: Option<String>,
    pub twilio_account_sid: Option<String>,
    pub twilio_auth_token: Option<String>,
    pub twilio_api_key_sid: Option<String>,
    pub twilio_api_key_secret: Option<String>,
    pub azure_encryption_scopes: Option<String>,
    pub ses_configuration_sets: Option<String>,
}

/// Global application configuration loaded from environment variables.
#[derive(Clone, Debug)]
pub struct Config {
    /// AWS access key ID for authentication
    pub access_key_id: Option<String>,
    /// AWS secret access key for authentication
    pub secret_access_key: Option<String>,
    /// Whether authentication is enforced
    pub enforce_auth: bool,
    /// Whether admin HTTP auth is bypassed even when provider auth is enabled
    pub admin_auth_disabled: bool,
    /// Path to filesystem storage directory
    pub blobs_path: String,
    /// Interval for running lifecycle rules
    pub lifecycle_interval: Duration,
    /// Port for the API server
    pub api_port: u16,
    /// Port for the UI server
    pub ui_port: u16,
    /// Maximum accepted HTTP request body size; provider data upload paths are
    /// streamed to disk while this per-request limit is enforced.
    pub max_request_bytes: usize,
    /// Port for the SMTP mail-capture server
    pub smtp_port: u16,
    /// Provider-native credentials and signing configuration.
    pub vendor_credentials: VendorCredentials,
    /// Streamable HTTP MCP endpoint authorization settings.
    pub mcp: McpConfig,
    /// Shared process admission and drain state. Cloned configurations retain one budget.
    pub runtime: std::sync::Arc<crate::runtime::RuntimeControl>,
}

/// Settings for the standard Streamable HTTP MCP endpoint.
#[derive(Clone, Debug, Default)]
pub struct McpConfig {
    /// Enable OAuth bearer authentication even if provider auth is disabled.
    pub auth_enabled: bool,
    /// Canonical absolute URI identifying this MCP resource, including `/mcp`.
    pub resource_url: Option<String>,
    /// External authorization server base URI advertised in protected-resource metadata.
    pub authorization_server: Option<String>,
    /// Expected JWT issuer.
    pub issuer: Option<String>,
    /// Expected JWT audience, normally equal to `resource_url`.
    pub audience: Option<String>,
    /// HTTPS JWKS endpoint used to validate external bearer tokens.
    pub jwks_url: Option<String>,
    /// Additional HTTP Host values accepted by the MCP transport.
    pub allowed_hosts: Vec<String>,
    /// Browser origins accepted by the MCP transport.
    pub allowed_origins: Vec<String>,
}

impl Config {
    pub fn from_env_with<F>(mut lookup: F) -> Self
    where
        F: FnMut(&str) -> Option<String>,
    {
        let access_key_id = lookup(ENV_SQRZL_ACCESS_KEY_ID);
        let secret_access_key = lookup(ENV_SQRZL_SECRET_ACCESS_KEY);
        let blobs_path =
            lookup(ENV_SQRZL_BLOBS_PATH).unwrap_or_else(|| DEFAULT_SQRZL_BLOBS_PATH.to_string());

        let lifecycle_interval_hours = lookup(ENV_SQRZL_LIFECYCLE_HOURS)
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_SQRZL_LIFECYCLE_HOURS);
        let api_port = lookup(ENV_SQRZL_API_PORT)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_SQRZL_API_PORT);
        let ui_port = lookup(ENV_SQRZL_UI_PORT)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_SQRZL_UI_PORT);
        let admin_auth_disabled = lookup(ENV_SQRZL_ADMIN_AUTH_DISABLED)
            .as_deref()
            .is_some_and(parse_bool_env);
        let max_request_bytes = lookup(ENV_SQRZL_MAX_REQUEST_BYTES)
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_SQRZL_MAX_REQUEST_BYTES);
        let smtp_port = lookup(ENV_SQRZL_SMTP_PORT)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_SQRZL_SMTP_PORT);
        let configured_mcp_auth = lookup(ENV_SQRZL_MCP_AUTH_ENABLED);
        let mcp = McpConfig {
            auth_enabled: false,
            resource_url: lookup(ENV_SQRZL_MCP_RESOURCE_URL),
            authorization_server: lookup(ENV_SQRZL_MCP_AUTHORIZATION_SERVER),
            issuer: lookup(ENV_SQRZL_MCP_ISSUER),
            audience: lookup(ENV_SQRZL_MCP_AUDIENCE),
            jwks_url: lookup(ENV_SQRZL_MCP_JWKS_URL),
            allowed_hosts: lookup(ENV_SQRZL_MCP_ALLOWED_HOSTS)
                .map(|value| parse_csv(&value))
                .unwrap_or_default(),
            allowed_origins: lookup(ENV_SQRZL_MCP_ALLOWED_ORIGINS)
                .map(|value| parse_csv(&value))
                .unwrap_or_default(),
        };
        let vendor_credentials = VendorCredentials {
            azure_account: lookup(ENV_AZURE_ACCOUNT),
            azure_account_key: lookup(ENV_AZURE_ACCOUNT_KEY),
            gcs_hmac_access_id: lookup(ENV_GCS_HMAC_ACCESS_ID),
            gcs_hmac_secret: lookup(ENV_GCS_HMAC_SECRET),
            oci_tenancy_ocid: lookup(ENV_OCI_TENANCY_OCID),
            oci_user_ocid: lookup(ENV_OCI_USER_OCID),
            oci_key_fingerprint: lookup(ENV_OCI_KEY_FINGERPRINT),
            oci_public_key_path: lookup(ENV_OCI_PUBLIC_KEY_PATH),
            sendgrid_api_key: lookup("SENDGRID_API_KEY"),
            acs_connection_string: lookup("ACS_CONNECTION_STRING"),
            twilio_account_sid: lookup("TWILIO_ACCOUNT_SID"),
            twilio_auth_token: lookup("TWILIO_AUTH_TOKEN"),
            twilio_api_key_sid: lookup("TWILIO_API_KEY_SID"),
            twilio_api_key_secret: lookup("TWILIO_API_KEY_SECRET"),
            azure_encryption_scopes: lookup("AZURE_ENCRYPTION_SCOPES"),
            ses_configuration_sets: lookup("SES_CONFIGURATION_SETS"),
        };

        let enforce_auth = access_key_id.is_some() && secret_access_key.is_some();

        let mut config = Self {
            access_key_id,
            secret_access_key,
            enforce_auth,
            admin_auth_disabled,
            blobs_path,
            lifecycle_interval: Duration::from_secs(
                lifecycle_interval_hours
                    .checked_mul(3600)
                    .unwrap_or(DEFAULT_SQRZL_LIFECYCLE_HOURS * 3600),
            ),
            api_port,
            ui_port,
            max_request_bytes,
            smtp_port,
            runtime: crate::runtime::RuntimeControl::new(crate::runtime::RuntimeLimits {
                max_connections: lookup("SQRZL_MAX_CONNECTIONS")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(128),
                max_requests: lookup("SQRZL_MAX_INFLIGHT_REQUESTS")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(4),
                max_mcp_sessions: lookup("SQRZL_MAX_MCP_SESSIONS")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(128),
                max_smtp_recipients: lookup("SQRZL_MAX_SMTP_RECIPIENTS")
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(1000),
                max_inflight_bytes: lookup("SQRZL_MAX_INFLIGHT_BYTES")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(512 * 1024 * 1024),
                drain_timeout: Duration::from_millis(
                    lookup("SQRZL_DRAIN_TIMEOUT_MS")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(30_000),
                ),
            }),
            vendor_credentials,
            mcp,
        };
        // Honor an explicit setting and keep existing resource servers protected.
        config.mcp.auth_enabled = configured_mcp_auth
            .as_deref()
            .map_or_else(|| config.mcp_oauth_settings_present(), parse_bool_env);
        config
    }

    /// Load configuration defaults without validation. Runtime entry points
    /// should use [`Self::try_from_env`] before opening storage or listeners.
    ///
    /// # Environment Variables
    ///
    /// - `SQRZL_ACCESS_KEY_ID`: AWS access key ID (optional)
    /// - `SQRZL_SECRET_ACCESS_KEY`: AWS secret access key (optional)
    /// - `SQRZL_BLOBS_PATH`: Path to storage directory (default: "./blobs")
    /// - `SQRZL_LIFECYCLE_HOURS`: Hours between lifecycle rule executions (default: 1)
    /// - `SQRZL_MAX_REQUEST_BYTES`: Maximum request body bytes accepted; provider data uploads stream to disk (default: 128 MiB)
    /// - `SQRZL_ADMIN_AUTH_DISABLED`: Disable `/admin/v1` session auth even when provider auth is enabled
    /// - `SQRZL_BUCKET_LIST`: Comma-delimited list of buckets to create on startup
    /// - `SQRZL_LOG_FORMAT`: Logging format (`text` by default, `json` for structured logs)
    /// - `SQRZL_SMTP_PORT`: Port for the SMTP mail-capture server (default: 2525)
    /// - `SQRZL_MCP_AUTH_ENABLED`: Require OAuth bearer tokens for MCP independently of provider authentication
    /// - `SQRZL_MCP_RESOURCE_URL`, `SQRZL_MCP_AUTHORIZATION_SERVER`,
    ///   `SQRZL_MCP_ISSUER`, `SQRZL_MCP_AUDIENCE`, `SQRZL_MCP_JWKS_URL`: External OAuth resource-server settings
    /// - `SQRZL_MCP_ALLOWED_HOSTS` / `SQRZL_MCP_ALLOWED_ORIGINS`: Comma-delimited MCP HTTP allowlists
    /// - `AZURE_ACCOUNT` / `AZURE_ACCOUNT_KEY`: Azure Shared Key and SAS override
    /// - `GCS_HMAC_ACCESS_ID` / `GCS_HMAC_SECRET`: GCS HMAC signing override
    /// - `OCI_TENANCY_OCID`, `OCI_USER_OCID`, `OCI_KEY_FINGERPRINT`,
    ///   `OCI_PUBLIC_KEY_PATH`: OCI RSA request-signing identity
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_env_with(|name| env::var(name).ok())
    }

    /// Load validated runtime settings before any listener starts.
    ///
    /// # Errors
    /// Rejects overflowing lifecycle intervals and incomplete credentials.
    pub fn try_from_env() -> Result<Self, String> {
        if let Some(hours) = env::var(ENV_SQRZL_LIFECYCLE_HOURS)
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
        {
            if hours.checked_mul(3600).is_none() {
                return Err("SQRZL_LIFECYCLE_HOURS exceeds the supported duration".to_string());
            }
        }
        for name in [
            "SQRZL_MAX_CONNECTIONS",
            "SQRZL_MAX_MCP_SESSIONS",
            "SQRZL_MAX_SMTP_RECIPIENTS",
            "SQRZL_MAX_INFLIGHT_REQUESTS",
            "SQRZL_MAX_INFLIGHT_BYTES",
            "SQRZL_DRAIN_TIMEOUT_MS",
        ] {
            if let Ok(value) = env::var(name) {
                if value.parse::<usize>().ok().is_none_or(|value| value == 0) {
                    return Err(format!("{name} must be a positive integer"));
                }
            }
        }
        let config = Self::from_env();
        if config.runtime.limits.drain_timeout > Duration::from_secs(300) {
            return Err("SQRZL_DRAIN_TIMEOUT_MS must not exceed 300000".into());
        }
        if config.runtime.limits.max_inflight_bytes < config.max_request_bytes {
            return Err("SQRZL_MAX_INFLIGHT_BYTES must be at least SQRZL_MAX_REQUEST_BYTES".into());
        }
        config.validate_vendor_credentials()?;
        config.validate_mcp_config()?;
        Ok(config)
    }

    /// Load comma-delimited startup bucket names from the environment.
    ///
    /// Empty segments are ignored, and names are trimmed of surrounding whitespace.
    #[must_use]
    pub fn startup_bucket_names_from_env() -> Vec<String> {
        Self::startup_bucket_names_from_env_with(|name| env::var(name).ok())
    }

    /// Whether the S3 listener should always take the bucket from the path.
    #[must_use]
    pub fn s3_path_style_only_from_env() -> bool {
        env::var("SQRZL_S3_PATH_STYLE_ONLY")
            .as_deref()
            .is_ok_and(parse_bool_env)
    }

    /// Load the configured logging format from the environment.
    ///
    /// Unknown values fall back to human-readable text logs.
    #[must_use]
    pub fn log_format_from_env() -> LogFormat {
        Self::log_format_from_env_with(|name| env::var(name).ok())
    }

    fn startup_bucket_names_from_env_with<F>(mut lookup: F) -> Vec<String>
    where
        F: FnMut(&str) -> Option<String>,
    {
        lookup(ENV_SQRZL_BUCKET_LIST)
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn log_format_from_env_with<F>(mut lookup: F) -> LogFormat
    where
        F: FnMut(&str) -> Option<String>,
    {
        match lookup(ENV_SQRZL_LOG_FORMAT)
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("json") => LogFormat::Json,
            _ => LogFormat::Text,
        }
    }

    /// Get the access key ID if authentication is enabled.
    #[must_use]
    pub fn access_key(&self) -> Option<&str> {
        self.access_key_id.as_deref()
    }

    /// Get the secret access key if authentication is enabled.
    #[must_use]
    pub fn secret_key(&self) -> Option<&str> {
        self.secret_access_key.as_deref()
    }

    /// Validate that provided credentials match configured credentials.
    ///
    /// If authentication is not enforced, this always returns `true`.
    #[must_use]
    pub fn validate_credentials(&self, provided_key: &str, provided_secret: &str) -> bool {
        if !self.enforce_auth {
            return true;
        }

        if let (Some(key), Some(secret)) = (self.access_key(), self.secret_key()) {
            provided_key == key && provided_secret == secret
        } else {
            false
        }
    }

    /// Whether the admin API should enforce session auth.
    #[must_use]
    pub fn admin_auth_enforced(&self) -> bool {
        self.enforce_auth && !self.admin_auth_disabled
    }

    /// Whether MCP must use OAuth bearer authentication.
    #[must_use]
    pub fn mcp_auth_enforced(&self) -> bool {
        self.mcp.auth_enabled
    }

    /// Validate the protected MCP resource-server configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when authentication is enabled without complete OAuth settings
    /// or when a configured URL is invalid.
    pub fn validate_mcp_config(&self) -> std::result::Result<(), String> {
        if !self.mcp_auth_enforced() {
            return Ok(());
        }
        let required = [
            ("SQRZL_MCP_RESOURCE_URL", self.mcp.resource_url.as_deref()),
            (
                "SQRZL_MCP_AUTHORIZATION_SERVER",
                self.mcp.authorization_server.as_deref(),
            ),
            ("SQRZL_MCP_ISSUER", self.mcp.issuer.as_deref()),
            ("SQRZL_MCP_AUDIENCE", self.mcp.audience.as_deref()),
            ("SQRZL_MCP_JWKS_URL", self.mcp.jwks_url.as_deref()),
        ];
        for (name, value) in required {
            if value.is_none_or(str::is_empty) {
                return Err(format!(
                    "{name} is required when MCP bearer auth is enabled"
                ));
            }
        }
        validate_absolute_url(
            self.mcp.resource_url.as_deref().unwrap_or_default(),
            false,
            "SQRZL_MCP_RESOURCE_URL",
        )?;
        validate_absolute_url(
            self.mcp.authorization_server.as_deref().unwrap_or_default(),
            false,
            "SQRZL_MCP_AUTHORIZATION_SERVER",
        )?;
        validate_absolute_url(
            self.mcp.jwks_url.as_deref().unwrap_or_default(),
            true,
            "SQRZL_MCP_JWKS_URL",
        )?;
        Ok(())
    }

    #[must_use]
    pub fn mcp_oauth_settings_present(&self) -> bool {
        self.mcp
            .resource_url
            .as_deref()
            .is_some_and(|value| !value.is_empty())
            && self
                .mcp
                .authorization_server
                .as_deref()
                .is_some_and(|value| !value.is_empty())
            && self
                .mcp
                .issuer
                .as_deref()
                .is_some_and(|value| !value.is_empty())
            && self
                .mcp
                .audience
                .as_deref()
                .is_some_and(|value| !value.is_empty())
            && self
                .mcp
                .jwks_url
                .as_deref()
                .is_some_and(|value| !value.is_empty())
    }

    #[must_use]
    pub fn azure_account(&self) -> Option<&str> {
        self.vendor_credentials
            .azure_account
            .as_deref()
            .or_else(|| self.access_key())
    }

    #[must_use]
    pub fn azure_account_key(&self) -> Option<&str> {
        self.vendor_credentials
            .azure_account_key
            .as_deref()
            .or_else(|| self.secret_key())
    }

    #[must_use]
    pub fn azure_auth_enforced(&self) -> bool {
        self.enforce_auth
            || self.vendor_credentials.azure_account.is_some()
            || self.vendor_credentials.azure_account_key.is_some()
    }

    #[must_use]
    pub fn gcs_hmac_access_id(&self) -> Option<&str> {
        self.vendor_credentials
            .gcs_hmac_access_id
            .as_deref()
            .or_else(|| self.access_key())
    }

    #[must_use]
    pub fn gcs_hmac_secret(&self) -> Option<&str> {
        self.vendor_credentials
            .gcs_hmac_secret
            .as_deref()
            .or_else(|| self.secret_key())
    }

    #[must_use]
    pub fn gcs_auth_enforced(&self) -> bool {
        self.enforce_auth
            || self.vendor_credentials.gcs_hmac_access_id.is_some()
            || self.vendor_credentials.gcs_hmac_secret.is_some()
    }

    #[must_use]
    pub fn oci_auth_enforced(&self) -> bool {
        self.enforce_auth
            || self.vendor_credentials.oci_tenancy_ocid.is_some()
            || self.vendor_credentials.oci_user_ocid.is_some()
            || self.vendor_credentials.oci_key_fingerprint.is_some()
            || self.vendor_credentials.oci_public_key_path.is_some()
    }

    #[must_use]
    pub fn oci_key_id(&self) -> Option<String> {
        Some(format!(
            "{}/{}/{}",
            self.vendor_credentials.oci_tenancy_ocid.as_deref()?,
            self.vendor_credentials.oci_user_ocid.as_deref()?,
            self.vendor_credentials.oci_key_fingerprint.as_deref()?
        ))
    }

    /// Reject incomplete provider-native authentication overrides before the
    /// API listeners start. Generic AWS credentials may supply the matching
    /// Azure or GCS value, preserving the documented fallback behavior.
    ///
    /// # Errors
    ///
    /// Returns an error when a provider-native credential set is incomplete or
    /// the configured OCI public key is not a readable file.
    pub fn validate_vendor_credentials(&self) -> Result<(), String> {
        self.validate_messaging_credentials()?;
        let azure_configured = self.vendor_credentials.azure_account.is_some()
            || self.vendor_credentials.azure_account_key.is_some();
        if azure_configured
            && (self.azure_account().is_none() || self.azure_account_key().is_none())
        {
            return Err(
                "AZURE_ACCOUNT and AZURE_ACCOUNT_KEY must both resolve when either is configured"
                    .to_string(),
            );
        }

        let gcs_configured = self.vendor_credentials.gcs_hmac_access_id.is_some()
            || self.vendor_credentials.gcs_hmac_secret.is_some();
        if gcs_configured
            && (self.gcs_hmac_access_id().is_none() || self.gcs_hmac_secret().is_none())
        {
            return Err(
                "GCS_HMAC_ACCESS_ID and GCS_HMAC_SECRET must both resolve when either is configured"
                    .to_string(),
            );
        }

        let oci_values = [
            self.vendor_credentials.oci_tenancy_ocid.as_deref(),
            self.vendor_credentials.oci_user_ocid.as_deref(),
            self.vendor_credentials.oci_key_fingerprint.as_deref(),
            self.vendor_credentials.oci_public_key_path.as_deref(),
        ];
        if oci_values.iter().any(Option::is_some) && oci_values.iter().any(Option::is_none) {
            return Err(
                "OCI_TENANCY_OCID, OCI_USER_OCID, OCI_KEY_FINGERPRINT, and OCI_PUBLIC_KEY_PATH must all be configured"
                    .to_string(),
            );
        }
        if let Some(path) = self.vendor_credentials.oci_public_key_path.as_deref() {
            if !std::path::Path::new(path).is_file() {
                return Err(format!(
                    "OCI_PUBLIC_KEY_PATH does not name a readable file: {path}"
                ));
            }
        }
        Ok(())
    }
    fn validate_messaging_credentials(&self) -> Result<(), String> {
        if self.access_key_id.is_some() != self.secret_access_key.is_some() {
            return Err("SQRZL_ACCESS_KEY_ID and SQRZL_SECRET_ACCESS_KEY must both be configured, or both absent for open mode".to_string());
        }
        let vendor = &self.vendor_credentials;
        for (name, value) in [
            ("SQRZL_ACCESS_KEY_ID", self.access_key_id.as_deref()),
            ("SQRZL_SECRET_ACCESS_KEY", self.secret_access_key.as_deref()),
            ("AZURE_ACCOUNT", vendor.azure_account.as_deref()),
            ("AZURE_ACCOUNT_KEY", vendor.azure_account_key.as_deref()),
            ("GCS_HMAC_ACCESS_ID", vendor.gcs_hmac_access_id.as_deref()),
            ("GCS_HMAC_SECRET", vendor.gcs_hmac_secret.as_deref()),
            ("OCI_TENANCY_OCID", vendor.oci_tenancy_ocid.as_deref()),
            ("OCI_USER_OCID", vendor.oci_user_ocid.as_deref()),
            ("OCI_KEY_FINGERPRINT", vendor.oci_key_fingerprint.as_deref()),
            ("OCI_PUBLIC_KEY_PATH", vendor.oci_public_key_path.as_deref()),
            ("SENDGRID_API_KEY", vendor.sendgrid_api_key.as_deref()),
            ("TWILIO_ACCOUNT_SID", vendor.twilio_account_sid.as_deref()),
            ("TWILIO_AUTH_TOKEN", vendor.twilio_auth_token.as_deref()),
            ("TWILIO_API_KEY_SID", vendor.twilio_api_key_sid.as_deref()),
            (
                "TWILIO_API_KEY_SECRET",
                vendor.twilio_api_key_secret.as_deref(),
            ),
        ] {
            if value.is_some_and(|value| value.trim().is_empty()) {
                return Err(format!("{name} must not be empty"));
            }
        }
        for (left_name, left, right_name, right) in [
            (
                "TWILIO_ACCOUNT_SID",
                &vendor.twilio_account_sid,
                "TWILIO_AUTH_TOKEN",
                &vendor.twilio_auth_token,
            ),
            (
                "TWILIO_API_KEY_SID",
                &vendor.twilio_api_key_sid,
                "TWILIO_API_KEY_SECRET",
                &vendor.twilio_api_key_secret,
            ),
        ] {
            if left.is_some() != right.is_some() {
                return Err(format!(
                    "{left_name} and {right_name} must both be configured"
                ));
            }
        }
        if vendor.twilio_api_key_sid.is_some() && vendor.twilio_account_sid.is_none() {
            return Err(
                "Twilio API key credentials require TWILIO_ACCOUNT_SID and TWILIO_AUTH_TOKEN"
                    .to_string(),
            );
        }
        if let Some(value) = &vendor.acs_connection_string {
            let valid = crate::auth::parse_connection_string(value).is_some_and(|connection| {
                let endpoint = connection.endpoint.parse::<http::Uri>().ok();
                endpoint.is_some_and(|uri| {
                    matches!(uri.scheme_str(), Some("http" | "https")) && uri.authority().is_some()
                }) && base64::engine::general_purpose::STANDARD
                    .decode(&connection.access_key)
                    .is_ok_and(|key| !key.is_empty())
            });
            if !valid {
                return Err(
                    "ACS_CONNECTION_STRING must include a valid endpoint and accesskey".to_string(),
                );
            }
        }
        Ok(())
    }
}

fn parse_bool_env(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn parse_csv(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn validate_absolute_url(
    value: &str,
    require_https: bool,
    name: &str,
) -> std::result::Result<(), String> {
    let url = reqwest::Url::parse(value).map_err(|_| format!("{name} must be an absolute URL"))?;
    if !matches!(url.scheme(), "https" | "http") || (require_https && url.scheme() != "https") {
        return Err(format!("{name} must use HTTPS"));
    }
    if url.host_str().is_none() || url.query().is_some() || url.fragment().is_some() {
        return Err(format!(
            "{name} must be an absolute URL without query or fragment"
        ));
    }
    if name == "SQRZL_MCP_RESOURCE_URL" && url.path() != "/mcp" {
        return Err("SQRZL_MCP_RESOURCE_URL must identify the /mcp endpoint".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_load_default_values_when_env_is_empty() {
        // Arrange
        // Act
        let config = Config::from_env_with(|_| None);
        let startup_buckets = Config::startup_bucket_names_from_env_with(|_| None);

        // Assert
        assert_eq!(config.access_key_id, None);
        assert_eq!(config.secret_access_key, None);
        assert!(!config.enforce_auth);
        assert!(!config.admin_auth_disabled);
        assert_eq!(config.blobs_path, DEFAULT_SQRZL_BLOBS_PATH);
        assert_eq!(
            config.lifecycle_interval,
            Duration::from_secs(DEFAULT_SQRZL_LIFECYCLE_HOURS * 3600)
        );
        assert_eq!(config.api_port, DEFAULT_SQRZL_API_PORT);
        assert_eq!(config.ui_port, DEFAULT_SQRZL_UI_PORT);
        assert_eq!(config.max_request_bytes, DEFAULT_SQRZL_MAX_REQUEST_BYTES);
        assert_eq!(config.smtp_port, DEFAULT_SQRZL_SMTP_PORT);
        assert_eq!(startup_buckets.len(), 0);
    }

    #[test]
    fn should_load_custom_values_when_env_contains_all_settings() {
        // Arrange
        // Act
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_ACCESS_KEY_ID => Some("test-key".to_string()),
            ENV_SQRZL_SECRET_ACCESS_KEY => Some("test-secret".to_string()),
            ENV_SQRZL_BLOBS_PATH => Some("/tmp/sqrzl-blobs".to_string()),
            ENV_SQRZL_LIFECYCLE_HOURS => Some("2".to_string()),
            ENV_SQRZL_API_PORT => Some("9100".to_string()),
            ENV_SQRZL_UI_PORT => Some("9101".to_string()),
            ENV_SQRZL_MAX_REQUEST_BYTES => Some("1024".to_string()),
            ENV_SQRZL_SMTP_PORT => Some("2626".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(config.access_key(), Some("test-key"));
        assert_eq!(config.secret_key(), Some("test-secret"));
        assert!(config.enforce_auth);
        assert!(!config.admin_auth_disabled);
        assert_eq!(config.blobs_path, "/tmp/sqrzl-blobs");
        assert_eq!(config.lifecycle_interval, Duration::from_hours(2));
        assert_eq!(config.api_port, 9100);
        assert_eq!(config.ui_port, 9101);
        assert_eq!(config.max_request_bytes, 1024);
        assert_eq!(config.smtp_port, 2626);
        assert!(config.validate_credentials("test-key", "test-secret"));
        assert!(!config.validate_credentials("wrong-key", "test-secret"));
    }

    #[test]
    fn should_load_unprefixed_vendor_credentials_with_generic_fallbacks() {
        // Arrange
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_ACCESS_KEY_ID => Some("generic-id".to_string()),
            ENV_SQRZL_SECRET_ACCESS_KEY => Some("generic-secret".to_string()),
            ENV_AZURE_ACCOUNT => Some("azure-account".to_string()),
            ENV_AZURE_ACCOUNT_KEY => Some("azure-key".to_string()),
            ENV_GCS_HMAC_ACCESS_ID => Some("gcs-id".to_string()),
            ENV_GCS_HMAC_SECRET => Some("gcs-secret".to_string()),
            ENV_OCI_TENANCY_OCID => Some("tenancy".to_string()),
            ENV_OCI_USER_OCID => Some("user".to_string()),
            ENV_OCI_KEY_FINGERPRINT => Some("aa:bb".to_string()),
            ENV_OCI_PUBLIC_KEY_PATH => Some("/keys/oci.pem".to_string()),
            _ => None,
        });
        let fallback = Config::from_env_with(|name| match name {
            ENV_SQRZL_ACCESS_KEY_ID => Some("generic-id".to_string()),
            ENV_SQRZL_SECRET_ACCESS_KEY => Some("generic-secret".to_string()),
            _ => None,
        });

        // Act
        let oci_key_id = config.oci_key_id();

        // Assert
        assert_eq!(config.azure_account(), Some("azure-account"));
        assert_eq!(config.azure_account_key(), Some("azure-key"));
        assert_eq!(config.gcs_hmac_access_id(), Some("gcs-id"));
        assert_eq!(config.gcs_hmac_secret(), Some("gcs-secret"));
        assert_eq!(oci_key_id.as_deref(), Some("tenancy/user/aa:bb"));
        assert!(config.azure_auth_enforced());
        assert!(config.gcs_auth_enforced());
        assert!(config.oci_auth_enforced());
        assert_eq!(fallback.azure_account(), Some("generic-id"));
        assert_eq!(fallback.gcs_hmac_secret(), Some("generic-secret"));
    }

    #[test]
    fn should_reject_partial_provider_native_credentials() {
        // Arrange
        let azure = Config::from_env_with(|name| match name {
            ENV_AZURE_ACCOUNT => Some("account".to_string()),
            _ => None,
        });
        let gcs = Config::from_env_with(|name| match name {
            ENV_GCS_HMAC_SECRET => Some("secret".to_string()),
            _ => None,
        });
        let oci = Config::from_env_with(|name| match name {
            ENV_OCI_TENANCY_OCID => Some("tenancy".to_string()),
            _ => None,
        });

        // Act
        let azure_error = azure.validate_vendor_credentials();
        let gcs_error = gcs.validate_vendor_credentials();
        let oci_error = oci.validate_vendor_credentials();

        // Assert
        assert!(azure_error.unwrap_err().contains("AZURE_ACCOUNT_KEY"));
        assert!(gcs_error.unwrap_err().contains("GCS_HMAC_ACCESS_ID"));
        assert!(oci_error.unwrap_err().contains("OCI_USER_OCID"));
    }

    #[test]
    fn should_keep_auth_disabled_when_only_one_credential_is_present() {
        // Arrange
        // Act
        let access_only = Config::from_env_with(|name| match name {
            ENV_SQRZL_ACCESS_KEY_ID => Some("test-key".to_string()),
            _ => None,
        });

        let secret_only = Config::from_env_with(|name| match name {
            ENV_SQRZL_SECRET_ACCESS_KEY => Some("test-secret".to_string()),
            _ => None,
        });

        // Assert
        assert!(!access_only.enforce_auth);
        assert!(!secret_only.enforce_auth);
        assert!(!access_only.admin_auth_disabled);
        assert!(!secret_only.admin_auth_disabled);
        assert!(access_only.validate_credentials("anything", "anything"));
        assert!(secret_only.validate_credentials("anything", "anything"));
    }

    #[test]
    fn should_fall_back_to_default_lifecycle_hours_when_env_value_is_invalid() {
        // Arrange
        // Act
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_BLOBS_PATH => Some("/tmp/custom-blobs".to_string()),
            ENV_SQRZL_LIFECYCLE_HOURS => Some("invalid".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(config.blobs_path, "/tmp/custom-blobs");
        assert_eq!(
            config.lifecycle_interval,
            Duration::from_secs(DEFAULT_SQRZL_LIFECYCLE_HOURS * 3600)
        );
        assert_eq!(config.api_port, DEFAULT_SQRZL_API_PORT);
        assert_eq!(config.ui_port, DEFAULT_SQRZL_UI_PORT);
        assert_eq!(config.max_request_bytes, DEFAULT_SQRZL_MAX_REQUEST_BYTES);
    }

    #[test]
    fn should_fall_back_to_default_lifecycle_hours_when_env_value_is_zero() {
        // Arrange
        // Act
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_LIFECYCLE_HOURS => Some("0".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(
            config.lifecycle_interval,
            Duration::from_secs(DEFAULT_SQRZL_LIFECYCLE_HOURS * 3600)
        );
    }

    #[test]
    fn should_allow_disabling_admin_auth_with_env_override() {
        // Arrange
        // Act
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_ACCESS_KEY_ID => Some("test-key".to_string()),
            ENV_SQRZL_SECRET_ACCESS_KEY => Some("test-secret".to_string()),
            ENV_SQRZL_ADMIN_AUTH_DISABLED => Some("true".to_string()),
            _ => None,
        });

        // Assert
        assert!(config.enforce_auth);
        assert!(config.admin_auth_disabled);
        assert!(!config.admin_auth_enforced());
    }

    #[test]
    fn should_fall_back_to_default_max_request_bytes_when_env_value_is_invalid() {
        // Arrange
        // Act
        let config = Config::from_env_with(|name| match name {
            ENV_SQRZL_MAX_REQUEST_BYTES => Some("0".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(config.max_request_bytes, DEFAULT_SQRZL_MAX_REQUEST_BYTES);
    }

    #[test]
    fn should_parse_comma_delimited_startup_bucket_names() {
        // Arrange
        // Act
        let startup_buckets = Config::startup_bucket_names_from_env_with(|name| match name {
            ENV_SQRZL_BUCKET_LIST => Some("alpha, beta , , gamma,delta ".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(
            startup_buckets,
            vec![
                "alpha".to_string(),
                "beta".to_string(),
                "gamma".to_string(),
                "delta".to_string(),
            ]
        );
    }

    #[test]
    fn should_load_text_log_format_by_default_when_env_is_empty() {
        // Arrange
        // Act
        let log_format = Config::log_format_from_env_with(|_| None);

        // Assert
        assert_eq!(log_format, LogFormat::Text);
    }

    #[test]
    fn should_load_json_log_format_when_env_requests_structured_logging() {
        // Arrange
        // Act
        let log_format = Config::log_format_from_env_with(|name| match name {
            ENV_SQRZL_LOG_FORMAT => Some("json".to_string()),
            _ => None,
        });

        // Assert
        assert_eq!(log_format, LogFormat::Json);
    }

    #[test]
    fn should_validate_mcp_oauth_resource_server_settings() {
        // Arrange
        let mut config = Config::from_env_with(|_| None);
        config.mcp.auth_enabled = true;

        // Act
        assert!(config
            .validate_mcp_config()
            .unwrap_err()
            .contains("SQRZL_MCP_RESOURCE_URL"));

        // Assert
        config.mcp.resource_url = Some("https://sqrzl.example/mcp".into());
        config.mcp.authorization_server = Some("https://auth.example".into());
        config.mcp.issuer = Some("https://auth.example/".into());
        config.mcp.audience = Some("https://sqrzl.example/mcp".into());
        config.mcp.jwks_url = Some("https://auth.example/jwks".into());
        assert!(config.validate_mcp_config().is_ok());

        config.mcp.resource_url = Some("https://sqrzl.example/proxy/mcp".into());
        assert!(config
            .validate_mcp_config()
            .unwrap_err()
            .contains("/mcp endpoint"));
    }

    #[test]
    fn should_keep_provider_auth_independent_of_mcp_oauth() {
        // Arrange
        let mut config = Config::from_env_with(|_| None);
        config.enforce_auth = true;
        config.access_key_id = Some("legacy-key".into());
        config.secret_access_key = Some("legacy-secret".into());

        // Act
        let validation = config.validate_mcp_config();

        // Assert
        assert!(validation.is_ok());
        assert!(config.admin_auth_enforced());
        assert!(!config.mcp_auth_enforced());
    }
    #[test]
    fn should_honor_explicit_mcp_auth_over_complete_oauth_settings() {
        // Arrange
        let oauth_lookup = |name: &str| {
            Some(
                match name {
                    ENV_SQRZL_MCP_RESOURCE_URL | ENV_SQRZL_MCP_AUDIENCE => {
                        "http://localhost:9001/mcp"
                    }
                    ENV_SQRZL_MCP_AUTHORIZATION_SERVER | ENV_SQRZL_MCP_ISSUER => {
                        "https://auth.example.test"
                    }
                    ENV_SQRZL_MCP_JWKS_URL => "https://auth.example.test/jwks",
                    _ => return None,
                }
                .to_string(),
            )
        };

        // Act
        let inferred = Config::from_env_with(oauth_lookup);
        let disabled = Config::from_env_with(|name| {
            if name == ENV_SQRZL_MCP_AUTH_ENABLED {
                Some("false".into())
            } else {
                oauth_lookup(name)
            }
        });

        // Assert
        assert!(inferred.mcp_auth_enforced());
        assert!(!disabled.mcp_auth_enforced());
    }

    #[test]
    fn should_reject_incomplete_generic_credentials() {
        // Arrange
        let config = Config::from_env_with(|name| {
            (name == ENV_SQRZL_ACCESS_KEY_ID).then(|| "configured".to_string())
        });

        // Act
        let result = config.validate_vendor_credentials();

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_parse_overflowing_lifecycle_hours_without_panicking() {
        // Arrange
        let lookup = |name: &str| (name == ENV_SQRZL_LIFECYCLE_HOURS).then(|| u64::MAX.to_string());

        // Act
        let result = std::panic::catch_unwind(|| Config::from_env_with(lookup));

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn should_reject_empty_native_storage_credentials() {
        // Arrange
        let cases = [
            [(ENV_AZURE_ACCOUNT, "account"), (ENV_AZURE_ACCOUNT_KEY, "")],
            [
                (ENV_GCS_HMAC_ACCESS_ID, ""),
                (ENV_GCS_HMAC_SECRET, "secret"),
            ],
        ];

        // Act
        let results = cases.map(|values| {
            Config::from_env_with(|name| {
                values
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_string())
            })
            .validate_vendor_credentials()
        });

        // Assert
        assert!(results.into_iter().all(|result| result.is_err()));
    }
}
