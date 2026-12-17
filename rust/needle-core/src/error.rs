use std::fmt;

/// Typed errors returned across the `needle-core` UniFFI boundary.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum NeedleError {
    InvalidJson { detail: String },
    MissingField { field: String },
    InvalidArgument { detail: String },
}

impl fmt::Display for NeedleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson { detail } => write!(f, "invalid JSON: {detail}"),
            Self::MissingField { field } => write!(f, "missing required field: {field}"),
            Self::InvalidArgument { detail } => write!(f, "invalid argument: {detail}"),
        }
    }
}

impl std::error::Error for NeedleError {}
