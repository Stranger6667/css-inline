#[cfg(not(target_arch = "wasm32"))]
use napi::{
    Env,
    bindgen_prelude::{PromiseRaw, Unknown},
};
#[cfg(not(target_arch = "wasm32"))]
use std::future::Future;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::JsValue;

const INVALID_URL: &str = "InvalidUrl";
#[cfg(not(target_arch = "wasm32"))]
const GENERIC_FAILURE: &str = "GenericFailure";

pub(crate) struct UrlError {
    pub(crate) error: url::ParseError,
    pub(crate) url: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl From<UrlError> for JsError {
    fn from(error: UrlError) -> Self {
        napi::Error::new(INVALID_URL, format!("{}: {}", error.error, error.url))
    }
}

#[cfg(target_arch = "wasm32")]
impl From<UrlError> for JsValue {
    fn from(error: UrlError) -> Self {
        error_with_code(
            &format!("{}: {}", error.error, error.url),
            Some(INVALID_URL),
        )
    }
}

pub(crate) struct InlineError(pub(crate) css_inline::InlineError);

impl InlineError {
    #[allow(deprecated)]
    fn code(&self) -> &'static str {
        match self.0 {
            css_inline::InlineError::MissingStylesheet { .. } => "MissingStylesheet",
            css_inline::InlineError::Io(_) => "Io",
            css_inline::InlineError::Network { .. } => "Network",
            css_inline::InlineError::UnsupportedFragmentOption => "UnsupportedFragmentOption",
            css_inline::InlineError::ConflictingOptions { .. } => "ConflictingOptions",
            _ => unreachable!("every `InlineError` variant has an error code"),
        }
    }

    /// The error text, naming options as they are written in JavaScript.
    #[allow(deprecated)]
    fn message(&self) -> String {
        match self.0 {
            css_inline::InlineError::UnsupportedFragmentOption => {
                "`keepAtRules` is not supported for fragment inlining".to_string()
            }
            _ => self.0.to_string(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl From<InlineError> for JsError {
    fn from(error: InlineError) -> Self {
        napi::Error::new(error.code(), error.message())
    }
}

#[cfg(target_arch = "wasm32")]
impl From<InlineError> for JsValue {
    fn from(error: InlineError) -> Self {
        error_with_code(&error.message(), Some(error.code()))
    }
}

/// An error with the default `GenericFailure` code.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn generic_failure(reason: &str) -> JsError {
    napi::Error::new(GENERIC_FAILURE, reason)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn generic_failure(reason: &str) -> JsError {
    error_with_code(reason, None)
}

#[cfg(target_arch = "wasm32")]
fn error_with_code(message: &str, code: Option<&str>) -> JsValue {
    let error = js_sys::Error::new(message);
    if let Some(code) = code {
        // Setting a property on a fresh `Error` object cannot fail
        let _ = js_sys::Reflect::set(&error, &"code".into(), &code.into());
    }
    error.into()
}

/// Run `future` on the async runtime and settle the returned promise with its result.
///
/// A rejection built off the JS thread carries only a `napi::Status` code, so the error object
/// is created here, on the JS thread, and passed on by reference to keep its `code`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn<'env>(
    env: &'env Env,
    future: impl Future<Output = Result<String, JsError>> + Send + 'static,
) -> napi::Result<PromiseRaw<'env, String>> {
    env.spawn_future_with_callback(async move { Ok(future.await) }, |env, result| {
        result.map_err(|error| {
            // SAFETY: `env` is the live environment of the JS thread running this callback
            let value = unsafe { napi::JsError::from(error).into_value(env.raw()) };
            napi::Error::from(unsafe { Unknown::from_raw_unchecked(env.raw(), value) })
        })
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) type JsError = JsValue;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type JsError = napi::Error<&'static str>;
