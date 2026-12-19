//! Errors returned by inlining.
use std::{
    error::Error,
    fmt,
    fmt::{Display, Formatter},
    io,
};

/// An error that aborts inlining.
#[derive(Debug)]
#[non_exhaustive]
pub enum InlineError {
    /// A stylesheet does not exist.
    #[non_exhaustive]
    MissingStylesheet {
        /// Location of the missing stylesheet.
        path: String,
    },
    /// Reading a stylesheet or writing the output failed. Loading a stylesheet whose Cargo feature
    /// is disabled fails with an error of kind [`io::ErrorKind::Unsupported`].
    Io(io::Error),
    /// Fetching a stylesheet failed.
    #[non_exhaustive]
    Network {
        /// The underlying error.
        error: Box<dyn Error + Send + Sync>,
        /// Location of the stylesheet.
        location: String,
    },
    /// `keep_at_rules` is enabled in fragment inlining.
    #[deprecated(
        since = "0.29.0",
        note = "Fragment inlining keeps at-rules with `keep_uninlined_css` set to `KeepUninlinedCss::AtRules`"
    )]
    UnsupportedFragmentOption,
    /// An option that `style_tags`, `link_tags` or `keep_uninlined_css` replace, such as
    /// `keep_at_rules`, contradicts them, or `keep_link_tags` needs `link_tags` to choose between
    /// loading the stylesheet and keeping the `<link>`.
    #[non_exhaustive]
    ConflictingOptions {
        /// The conflicting options and how to fix them.
        message: String,
    },
}

impl InlineError {
    /// The stylesheet at `path` does not exist.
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
    #[allow(deprecated)]
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            InlineError::Io(error) => error.source(),
            InlineError::Network { error, .. } => error.source(),
            InlineError::MissingStylesheet { .. }
            | InlineError::UnsupportedFragmentOption
            | InlineError::ConflictingOptions { .. } => None,
        }
    }
}

impl Display for InlineError {
    #[allow(deprecated)]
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
            Self::ConflictingOptions { message } => f.write_str(message),
        }
    }
}
