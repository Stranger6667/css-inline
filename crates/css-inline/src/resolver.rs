use crate::{InlineError, Result};
use percent_encoding::percent_decode_str;
use std::{borrow::Cow, io::ErrorKind, path::Path};
#[cfg(feature = "async")]
use std::{future::Future, pin::Pin};

/// Turn a `file://` URL into a filesystem path.
///
/// Percent-decodes the path and handles Windows drive letters. In URLs with a host
/// (e.g. `file://relative-dir/`), the host is the first segment of a relative path.
fn to_file_path(location: &str) -> Cow<'_, Path> {
    #[cfg(any(unix, windows, target_os = "redox", target_os = "wasi"))]
    if let Ok(url) = url::Url::parse(location) {
        if url.scheme() == "file" && url.host().is_none() {
            if let Ok(path) = url.to_file_path() {
                return Cow::Owned(path);
            }
        }
    }
    let path = location.trim_start_matches("file://");
    match percent_decode_str(path).decode_utf8() {
        Ok(Cow::Owned(decoded)) => Cow::Owned(decoded.into()),
        _ => Cow::Borrowed(Path::new(path)),
    }
}

/// Whether `location` has the `http` or `https` scheme.
fn is_http_url(location: &str) -> bool {
    let location = location.as_bytes();
    location
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"http:"))
        || location
            .get(..6)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"https:"))
}

fn unsupported(reason: &str) -> InlineError {
    std::io::Error::new(ErrorKind::Unsupported, reason).into()
}

/// The future returned by [`StylesheetResolver::retrieve_async`].
#[cfg(all(feature = "async", not(target_family = "wasm")))]
pub type RetrieveFuture<'a> = Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>>;
/// The future returned by [`StylesheetResolver::retrieve_async`].
#[cfg(all(feature = "async", target_family = "wasm"))]
pub type RetrieveFuture<'a> = Pin<Box<dyn Future<Output = Result<String>> + 'a>>;

/// Loads external stylesheets. Set a custom one with
/// [`InlineOptions::resolver`](crate::InlineOptions::resolver).
pub trait StylesheetResolver: Send + Sync {
    /// Load the stylesheet at `location`, an absolute URL or a filesystem path. Calls
    /// [`retrieve_from_url`](Self::retrieve_from_url) for `http` and `https` URLs and
    /// [`retrieve_from_path`](Self::retrieve_from_path) for everything else.
    ///
    /// # Errors
    ///
    /// Returns an error if loading fails, or if the Cargo feature for that kind of location
    /// (`http` or `file`) is disabled.
    fn retrieve(&self, location: &str) -> Result<String> {
        if is_http_url(location) {
            #[cfg(feature = "http")]
            {
                self.retrieve_from_url(location)
            }

            #[cfg(not(feature = "http"))]
            {
                Err(std::io::Error::new(
                    ErrorKind::Unsupported,
                    "Loading external URLs requires the `http` feature",
                )
                .into())
            }
        } else {
            #[cfg(feature = "file")]
            {
                self.retrieve_from_path(location)
            }
            #[cfg(not(feature = "file"))]
            {
                Err(std::io::Error::new(
                    ErrorKind::Unsupported,
                    "Loading local files requires the `file` feature",
                )
                .into())
            }
        }
    }
    /// Load the stylesheet at an `http` or `https` URL.
    ///
    /// # Errors
    ///
    /// Returns an error if fetching fails. The default implementation always returns an
    /// [`InlineError::Io`] error of kind `Unsupported`.
    fn retrieve_from_url(&self, url: &str) -> Result<String> {
        Err(unsupported(&format!(
            "Loading external URLs is not supported: {url}"
        )))
    }
    /// Load the stylesheet at a filesystem path or `file://` URL.
    ///
    /// # Errors
    ///
    /// Returns [`InlineError::MissingStylesheet`] if the file does not exist and
    /// [`InlineError::Io`] if reading it fails.
    fn retrieve_from_path(&self, path: &str) -> Result<String> {
        let path = to_file_path(path);
        std::fs::read_to_string(&path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => InlineError::MissingStylesheet {
                path: path.display().to_string(),
            },
            #[cfg(target_family = "wasm")]
            ErrorKind::Unsupported => unsupported(&format!(
                "Loading local files is not supported on WASM: {}",
                path.display()
            )),
            _ => InlineError::Io(error),
        })
    }
    /// Non-blocking version of [`StylesheetResolver::retrieve`]. The default implementation calls
    /// the blocking `retrieve`; override it to keep the executor free.
    ///
    /// # Errors
    ///
    /// Same as [`StylesheetResolver::retrieve`].
    #[cfg(feature = "async")]
    fn retrieve_async<'a>(&'a self, location: &'a str) -> RetrieveFuture<'a> {
        Box::pin(async move { self.retrieve(location) })
    }
}

/// TLS with `ring` and the bundled Mozilla roots, passed per client to leave the process-wide
/// `rustls` provider to the host application.
#[cfg(all(feature = "http", not(target_family = "wasm")))]
fn tls_config() -> rustls::ClientConfig {
    static CONFIG: std::sync::OnceLock<rustls::ClientConfig> = std::sync::OnceLock::new();
    CONFIG
        .get_or_init(|| {
            // Deprecated only for lacking post-quantum key exchange; switching providers would
            // change the native build of every binding
            #[allow(deprecated)]
            let provider = rustls::crypto::ring::default_provider();
            rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(provider))
                .with_safe_default_protocol_versions()
                .expect("`ring` supports the default protocol versions")
                .with_root_certificates(rustls::RootCertStore {
                    roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
                })
                .with_no_client_auth()
        })
        .clone()
}

#[cfg(all(feature = "http", feature = "async", not(target_family = "wasm")))]
fn async_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls_config())
        .build()
}

#[cfg(all(feature = "http", feature = "async", target_family = "wasm"))]
fn async_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder().build()
}

/// The resolver inliners use unless [`InlineOptions::resolver`](crate::InlineOptions::resolver)
/// sets another one.
#[derive(Debug, Default)]
pub struct DefaultStylesheetResolver {
    _private: (),
}

impl DefaultStylesheetResolver {
    /// Create a resolver that loads remote stylesheets with the `http` feature and local files
    /// with the `file` feature.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl StylesheetResolver for DefaultStylesheetResolver {
    #[cfg(all(feature = "http", not(target_family = "wasm")))]
    fn retrieve_from_url(&self, url: &str) -> Result<String> {
        let into_error = |error: reqwest::Error| InlineError::Network {
            error: Box::new(error),
            location: url.to_string(),
        };
        reqwest::blocking::Client::builder()
            .tls_backend_preconfigured(tls_config())
            .build()
            .map_err(into_error)?
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(into_error)?
            .text()
            .map_err(into_error)
    }

    #[cfg(feature = "async")]
    fn retrieve_async<'a>(&'a self, location: &'a str) -> RetrieveFuture<'a> {
        Box::pin(async move {
            if !is_http_url(location) {
                #[cfg(target_family = "wasm")]
                return self.retrieve(location);
                #[cfg(not(target_family = "wasm"))]
                {
                    let (tx, rx) = futures_channel::oneshot::channel();
                    let location = location.to_string();
                    std::thread::spawn(move || {
                        tx.send(DefaultStylesheetResolver::new().retrieve(&location))
                    });
                    return rx.await.expect("Stylesheet reading thread panicked");
                }
            }
            #[cfg(feature = "http")]
            {
                let into_error = |error: reqwest::Error| InlineError::Network {
                    error: Box::new(error),
                    location: location.to_string(),
                };
                async_client()
                    .map_err(into_error)?
                    .get(location)
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(into_error)?
                    .text()
                    .await
                    .map_err(into_error)
            }
            #[cfg(not(feature = "http"))]
            {
                Err(unsupported(
                    "Loading external URLs requires the `http` feature",
                ))
            }
        })
    }
}
