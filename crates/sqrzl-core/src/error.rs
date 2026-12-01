use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Bucket already exists")]
    BucketAlreadyExists,

    #[error("Bucket not found")]
    BucketNotFound,

    #[error("Bucket not empty")]
    BucketNotEmpty,

    #[error("Key not found")]
    KeyNotFound,

    #[error("Invalid request")]
    InvalidRequest(String),

    #[error("Method not allowed")]
    MethodNotAllowed(String),

    #[error("Route not found")]
    RouteNotFound(String),

    #[error("Access denied")]
    AccessDenied,

    #[error("Invalid multipart upload ID")]
    InvalidUploadId,

    #[error("No such upload")]
    NoSuchUpload,

    #[error("Invalid part number")]
    InvalidPartNumber,

    #[error("Invalid part order")]
    InvalidPartOrder,

    #[error("Your proposed upload is smaller than the minimum allowed object size")]
    EntityTooSmall,

    #[error("Your proposed upload exceeds the maximum allowed object size")]
    EntityTooLarge,

    #[error("Incomplete multipart upload")]
    IncompleteMultipartUpload,

    #[error("The checksum does not match the uploaded bytes")]
    BadDigest,

    #[error("The publication precondition failed")]
    PreconditionFailed,

    #[error("No such version")]
    NoSuchVersion,

    #[error("No such lifecycle configuration")]
    NoSuchLifecycleConfiguration,

    #[error("Invalid policy")]
    InvalidPolicy(String),

    #[error("Internal server error")]
    InternalError(String),

    #[error("Signature does not match")]
    SignatureDoesNotMatch,

    #[error("Message not found")]
    MessageNotFound,

    #[error("Projected materialized capture exceeds the local 64 MiB aggregate limit")]
    CaptureTooLarge,
    #[error("Mail attachment capture exceeds the local 320 MiB aggregate limit")]
    AttachmentCaptureTooLarge,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    #[must_use]
    pub fn status_code(&self) -> http::StatusCode {
        match self {
            Error::PreconditionFailed => http::StatusCode::PRECONDITION_FAILED,
            Error::CaptureTooLarge | Error::AttachmentCaptureTooLarge => {
                http::StatusCode::PAYLOAD_TOO_LARGE
            }
            Error::BucketAlreadyExists | Error::BucketNotEmpty => http::StatusCode::CONFLICT,
            Error::BucketNotFound
            | Error::KeyNotFound
            | Error::RouteNotFound(_)
            | Error::InvalidUploadId
            | Error::NoSuchUpload
            | Error::NoSuchVersion
            | Error::NoSuchLifecycleConfiguration
            | Error::MessageNotFound => http::StatusCode::NOT_FOUND,
            Error::BadDigest
            | Error::InvalidRequest(_)
            | Error::InvalidPartNumber
            | Error::InvalidPartOrder
            | Error::EntityTooSmall
            | Error::EntityTooLarge
            | Error::IncompleteMultipartUpload
            | Error::InvalidPolicy(_) => http::StatusCode::BAD_REQUEST,
            Error::MethodNotAllowed(_) => http::StatusCode::METHOD_NOT_ALLOWED,
            Error::AccessDenied | Error::SignatureDoesNotMatch => http::StatusCode::FORBIDDEN,
            Error::InternalError(_) => http::StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    #[must_use]
    pub fn error_code(&self) -> &'static str {
        match self {
            Error::BadDigest => "BadDigest",
            Error::PreconditionFailed => "PreconditionFailed",
            Error::CaptureTooLarge | Error::AttachmentCaptureTooLarge => "RequestEntityTooLarge",
            Error::BucketAlreadyExists => "BucketAlreadyExists",
            Error::BucketNotFound => "NoSuchBucket",
            Error::BucketNotEmpty => "BucketNotEmpty",
            Error::KeyNotFound => "NoSuchKey",
            Error::InvalidRequest(_) => "InvalidRequest",
            Error::MethodNotAllowed(_) => "MethodNotAllowed",
            Error::RouteNotFound(_) => "NotFound",
            Error::AccessDenied => "AccessDenied",
            Error::InvalidUploadId | Error::NoSuchUpload => "NoSuchUpload",
            Error::InvalidPartNumber => "InvalidPartNumber",
            Error::InvalidPartOrder => "InvalidPartOrder",
            Error::EntityTooSmall => "EntityTooSmall",
            Error::EntityTooLarge => "EntityTooLarge",
            Error::IncompleteMultipartUpload => "IncompleteMultipartUpload",
            Error::NoSuchVersion => "NoSuchVersion",
            Error::NoSuchLifecycleConfiguration => "NoSuchLifecycleConfiguration",
            Error::InvalidPolicy(_) => "MalformedPolicy",
            Error::SignatureDoesNotMatch => "SignatureDoesNotMatch",
            Error::MessageNotFound => "MessageNotFound",
            Error::InternalError(_) => "InternalError",
        }
    }
}

impl From<Error> for String {
    fn from(err: Error) -> Self {
        err.to_string()
    }
}
