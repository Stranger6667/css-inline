//! Errors that may happen during inlining.
use std::{
    error::Error,
    fmt,
    fmt::{Display, Formatter},
    io,
};

/// Inlining error
#[derive(Debug)]
pub enum InlineError {
    /// Missing stylesheet file.
    MissingStyleSheet {
        /// Path to the missing file.
        path: String,
    },
    /// Input-output error. May happen during writing the resulting HTML or retrieving a stylesheet
    /// from the filesystem.
    Io(io::Error),
    /// Network-related problem. E.g. resource is not available.
    Network {
        /// Original network error.
        error: Box<dyn Error + Send + Sync>,
        /// The stylesheet location caused the error.
        location: String,
    },
    /// Option that is not supported for fragment inlining.
    UnsupportedFragmentOption,
    /// Remote stylesheet missing from the stylesheet cache while offline mode is enabled.
    StylesheetNotCached {
        /// The stylesheet location.
        location: String,
    },
}

impl From<io::Error> for InlineError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl Error for InlineError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            InlineError::Io(error) => Some(error),
            InlineError::Network { error, .. } => Some(error.as_ref()),
            InlineError::MissingStyleSheet { .. }
            | InlineError::UnsupportedFragmentOption
            | InlineError::StylesheetNotCached { .. } => None,
        }
    }
}

impl Display for InlineError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Network { error, location } => f.write_fmt(format_args!("{error}: {location}")),
            Self::MissingStyleSheet { path } => {
                f.write_fmt(format_args!("Missing stylesheet file: {path}"))
            }
            Self::UnsupportedFragmentOption => {
                f.write_str("`keep_at_rules` is not supported for fragment inlining")
            }
            Self::StylesheetNotCached { location } => f.write_fmt(format_args!(
                "`{location}` is not in the stylesheet cache and offline mode is enabled; disable offline mode to fetch it"
            )),
        }
    }
}
