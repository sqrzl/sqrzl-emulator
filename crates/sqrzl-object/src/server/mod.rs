mod handlers;
mod http;
pub mod streaming;

#[cfg(test)]
pub(crate) use handlers::handle_request as handle_s3_request;
pub(crate) use handlers::handle_routed_request as handle_routed_s3_request;
pub use http::{RouteMatch, Router};
#[cfg(test)]
pub(crate) use sqrzl_core::server::http::SpooledPayload;
pub(crate) use sqrzl_core::server::{RequestExt, ResponseBuilder};

pub use handlers::cors::{delete_bucket_cors, get_bucket_cors, put_bucket_cors, CorsRule};

pub(crate) use handlers::verify_sigv4_signature;
