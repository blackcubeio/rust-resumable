//! The errors of the resumable upload — the exceptions of `blackcube/resumable` and the ones of the file provider it
//! lets through, each under the name and with the message the PHP gives it.

use std::fmt;

use blackcube_fileprovider::FileProviderError;

/// Why the resumable upload refuses.
#[derive(Debug, Clone, PartialEq)]
pub enum ResumableError {
    /// An endpoint is read and was not configured — the `\RuntimeException` of `ResumableConfig`.
    Runtime(String),
    /// A file to delete is not in the temporary store — the `\InvalidArgumentException` of
    /// `ResumableService::deleteTmpFile()`.
    InvalidArgument(String),
    /// What the file provider refused: the PHP lets its exceptions through.
    FileProvider(FileProviderError),
}

impl ResumableError {
    /// An endpoint that was not configured, under its name in the PHP (`uploadEndpoint`). The PHP goes on with
    /// where its configuration is set (`params.php`): left out, as `blackcube-fileprovider` leaves it out.
    pub fn endpoint_not_configured(name: &str) -> ResumableError {
        ResumableError::Runtime(format!("{name} is not configured."))
    }

    /// A file to delete that is not in the temporary store.
    pub fn not_temporary() -> ResumableError {
        ResumableError::InvalidArgument("Can only delete temporary files".to_string())
    }

    /// The name of the error in the PHP, without its namespace.
    pub fn name(&self) -> &'static str {
        match self {
            ResumableError::Runtime(_) => "RuntimeException",
            ResumableError::InvalidArgument(_) => "InvalidArgumentException",
            ResumableError::FileProvider(error) => error.name(),
        }
    }

    /// The message of the error.
    pub fn message(&self) -> &str {
        match self {
            ResumableError::Runtime(message) | ResumableError::InvalidArgument(message) => message,
            ResumableError::FileProvider(error) => error.message(),
        }
    }
}

impl From<FileProviderError> for ResumableError {
    fn from(error: FileProviderError) -> ResumableError {
        ResumableError::FileProvider(error)
    }
}

impl fmt::Display for ResumableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message())
    }
}

impl std::error::Error for ResumableError {}
