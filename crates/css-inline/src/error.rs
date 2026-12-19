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
    /// `base_url`, a custom `resolver` or `cache` is set while `link_tags` is not
    /// [`TagHandling::Inline`](crate::TagHandling::Inline), the only value that loads stylesheets.
    #[non_exhaustive]
    UnusedLoadingOptions {
        /// The options that are set, such as `base_url`.
        options: Vec<&'static str>,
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
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            InlineError::Io(error) => error.source(),
            InlineError::Network { error, .. } => error.source(),
            InlineError::MissingStylesheet { .. } | InlineError::UnusedLoadingOptions { .. } => {
                None
            }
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
            Self::UnusedLoadingOptions { options } => {
                let names: Vec<String> = options.iter().map(|name| format!("`{name}`")).collect();
                let (subject, verb, object) = match names.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        (format!("{} and {last}", rest.join(", ")), "are", "them")
                    }
                    _ => (names.concat(), "is", "it"),
                };
                write!(
                    f,
                    "{subject} {verb} used only with `link_tags=\"inline\"`: set `link_tags=\"inline\"` or remove {object}"
                )
            }
        }
    }
}
