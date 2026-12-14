//! Errors that may happen during inlining.
use std::{
    error::Error,
    fmt,
    fmt::{Display, Formatter},
    io,
};

/// Inlining error
#[derive(Debug)]
#[non_exhaustive]
pub enum InlineError {
    /// Missing stylesheet file.
    #[non_exhaustive]
    MissingStylesheet {
        /// Path to the missing file.
        path: String,
    },
    /// Input-output error. May happen during writing the resulting HTML or retrieving a stylesheet
    /// from the filesystem.
    Io(io::Error),
    /// Network-related problem. E.g. resource is not available.
    #[non_exhaustive]
    Network {
        /// Original network error.
        error: Box<dyn Error + Send + Sync>,
        /// The stylesheet location caused the error.
        location: String,
    },
    /// Option that is not supported for fragment inlining.
    UnsupportedFragmentOption,
}

impl InlineError {
    /// A stylesheet file at `path` does not exist.
    ///
    /// For returning this error from a custom [`StylesheetResolver`](crate::StylesheetResolver).
    #[must_use]
    pub fn missing_stylesheet(path: impl Into<String>) -> Self {
        Self::MissingStylesheet { path: path.into() }
    }

    /// Loading the stylesheet at `location` failed with `error`.
    ///
    /// For returning this error from a custom [`StylesheetResolver`](crate::StylesheetResolver).
    #[must_use]
    pub fn network(
        error: impl Into<Box<dyn Error + Send + Sync>>,
        location: impl Into<String>,
    ) -> Self {
        Self::Network {
            error: error.into(),
            location: location.into(),
        }
    }
}

impl From<io::Error> for InlineError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl Error for InlineError {
    // `Display` already prints the wrapped error, so the chain continues from its source
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            InlineError::Io(error) => error.source(),
            InlineError::Network { error, .. } => error.source(),
            InlineError::MissingStylesheet { .. } | InlineError::UnsupportedFragmentOption => None,
        }
    }
}

impl Display for InlineError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Network { error, location } => f.write_fmt(format_args!("{error}: {location}")),
            Self::MissingStylesheet { path } => {
                f.write_fmt(format_args!("Missing stylesheet file: {path}"))
            }
            Self::UnsupportedFragmentOption => {
                f.write_str("`keep_at_rules` is not supported for fragment inlining")
            }
        }
    }
}
