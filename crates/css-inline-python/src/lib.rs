//! Python bindings for css-inline
#![warn(
    clippy::pedantic,
    clippy::doc_markdown,
    clippy::redundant_closure,
    clippy::explicit_iter_loop,
    clippy::match_same_arms,
    clippy::needless_borrow,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::unwrap_used,
    clippy::map_unwrap_or,
    clippy::trivially_copy_pass_by_ref,
    clippy::needless_pass_by_value,
    missing_debug_implementations,
    trivial_casts,
    trivial_numeric_casts,
    unused_extern_crates,
    unused_import_braces,
    variant_size_differences,
    rust_2018_idioms,
    rust_2018_compatibility,
    rust_2021_compatibility
)]
use std::{
    borrow::Cow,
    ffi::CString,
    fmt::Write,
    num::NonZeroUsize,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

use ::css_inline as rust_inline;
use pyo3::{create_exception, exceptions, prelude::*, types::PyString, wrap_pyfunction};
use rayon::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::resume_unwind;
#[cfg(not(target_arch = "wasm32"))]
use tokio::task::JoinHandle;

create_exception!(
    css_inline,
    InlineError,
    exceptions::PyValueError,
    "An error that can occur during CSS inlining"
);
create_exception!(
    css_inline,
    MissingStylesheetError,
    InlineError,
    "A stylesheet file does not exist"
);
create_exception!(
    css_inline,
    IoError,
    InlineError,
    "A stylesheet file cannot be read"
);
create_exception!(
    css_inline,
    NetworkError,
    InlineError,
    "A remote stylesheet cannot be loaded"
);
create_exception!(
    css_inline,
    UnsupportedFragmentOptionError,
    InlineError,
    "An option is not supported for fragment inlining"
);
create_exception!(
    css_inline,
    InvalidUrlError,
    InlineError,
    "`base_url` or `rewrite_urls_against` is not a valid URL"
);

struct InlineErrorWrapper(rust_inline::InlineError);

impl InlineErrorWrapper {
    #[allow(deprecated)]
    fn with_message(&self, message: String) -> PyErr {
        match self.0 {
            rust_inline::InlineError::MissingStylesheet { .. } => {
                MissingStylesheetError::new_err(message)
            }
            rust_inline::InlineError::Io(_) => IoError::new_err(message),
            rust_inline::InlineError::Network { .. } => NetworkError::new_err(message),
            rust_inline::InlineError::UnsupportedFragmentOption => {
                UnsupportedFragmentOptionError::new_err(message)
            }
            rust_inline::InlineError::ConflictingOptions { .. } => InlineError::new_err(message),
            _ => unreachable!("every `InlineError` variant has an exception class"),
        }
    }
}

impl From<InlineErrorWrapper> for PyErr {
    fn from(error: InlineErrorWrapper) -> Self {
        error.with_message(error.0.to_string())
    }
}

/// Collect batch results, reporting the error of the first failing document by its index.
fn collect_batch(results: Vec<rust_inline::Result<String>>) -> PyResult<Vec<String>> {
    let mut output = Vec::with_capacity(results.len());
    for (index, result) in results.into_iter().enumerate() {
        match result {
            Ok(inlined) => output.push(inlined),
            Err(error) => {
                let error = InlineErrorWrapper(error);
                return Err(error.with_message(format!("htmls[{index}]: {}", error.0)));
            }
        }
    }
    Ok(output)
}

struct UrlError {
    error: url::ParseError,
    url: String,
}

impl From<UrlError> for PyErr {
    fn from(error: UrlError) -> Self {
        InvalidUrlError::new_err(format!("{}: {}", error.error, error.url))
    }
}

fn parse_url(url: Option<String>) -> PyResult<Option<rust_inline::Url>> {
    Ok(if let Some(url) = url {
        Some(rust_inline::Url::parse(url.as_str()).map_err(|error| UrlError { error, url })?)
    } else {
        None
    })
}

/// Parse a URL that relative URLs are resolved against.
fn parse_base_url(url: Option<String>) -> PyResult<Option<rust_inline::Url>> {
    Ok(if let Some(url) = url {
        let parsed = rust_inline::Url::parse(url.as_str()).map_err(|error| UrlError {
            error,
            url: url.clone(),
        })?;
        if parsed.cannot_be_a_base() {
            return Err(UrlError {
                error: url::ParseError::RelativeUrlWithCannotBeABaseBase,
                url,
            }
            .into());
        }
        Some(parsed)
    } else {
        None
    })
}

/// Template syntaxes from preset names and start and end delimiter pairs.
fn template_syntax(
    names: Option<Vec<String>>,
    delimiters: Option<Vec<(String, String)>>,
) -> PyResult<Vec<rust_inline::TemplateSyntax>> {
    let mut syntax = Vec::new();
    for name in names.unwrap_or_default() {
        syntax.push(
            name.parse()
                .map_err(|error: rust_inline::ParseTemplateSyntaxError| {
                    exceptions::PyValueError::new_err(error.to_string())
                })?,
        );
    }
    for (start, end) in delimiters.unwrap_or_default() {
        syntax.push(rust_inline::TemplateSyntax::custom(start, end));
    }
    Ok(syntax)
}

/// Options replaced by `style_tags`, `link_tags` and `keep_uninlined_css`.
const REPLACED_OPTIONS: [&str; 7] = [
    "inline_style_tags",
    "keep_style_tags",
    "remove_inlined_selectors",
    "keep_at_rules",
    "load_remote_stylesheets",
    "keep_link_tags",
    "remove_unused_at_rules",
];

/// Replaced options already warned about, one bit each in `REPLACED_OPTIONS` order.
static WARNED_REPLACED_OPTIONS: AtomicU8 = AtomicU8::new(0);
static WARNED_DEFAULT_CHANGES: AtomicBool = AtomicBool::new(false);

/// The deprecation message of a replaced option, with the call that replaces every replaced option.
fn replaced_option_message(option: &str, replacement: rust_inline::Replacement) -> String {
    let style_tags = format!("style_tags=\"{}\"", replacement.style_tags);
    let kept = format!("keep_uninlined_css=\"{}\"", replacement.keep_uninlined_css);
    let mut message =
        format!("`{option}` is deprecated; in place of the deprecated options, pass `");
    if let Some(link_tags) = replacement.link_tags {
        write!(message, "{style_tags}, link_tags=\"{link_tags}\", {kept}`")
            .expect("Failed to write to buffer");
    } else {
        write!(message, "{style_tags}, {kept}` with `link_tags=\"inline\"` (stylesheet loaded, `<link>` removed) or `link_tags=\"keep\"` (`<link>` kept, not loaded)")
            .expect("Failed to write to buffer");
    }
    if replacement.style_at_rules_without_inlining {
        message.push_str(
            "; `<style>` at-rules are no longer kept: `style_tags=\"inline\"` keeps them and inlines the other rules",
        );
    }
    message
}

/// Warn about each replaced option passed, once per process, and about the dimension options.
fn warn_deprecated_options(
    py: Python<'_>,
    options: &rust_inline::InlineOptions<'_>,
    replaced: [Option<bool>; 7],
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
) -> PyResult<()> {
    let category = py.get_type::<exceptions::PyFutureWarning>();
    let replacement = options.replacement();
    for (index, (option, value)) in REPLACED_OPTIONS.iter().zip(replaced).enumerate() {
        let bit = 1 << index;
        if value.is_some() && WARNED_REPLACED_OPTIONS.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
            let message = CString::new(replaced_option_message(option, replacement))?;
            PyErr::warn(py, &category, &message, 1)?;
        }
    }
    for (used, message) in [
        (
            apply_width_attributes.is_some(),
            c"`apply_width_attributes` is deprecated, use `css_to_attributes`",
        ),
        (
            apply_height_attributes.is_some(),
            c"`apply_height_attributes` is deprecated, use `css_to_attributes`",
        ),
    ] {
        if used {
            PyErr::warn(py, &category, message, 1)?;
        }
    }
    Ok(())
}

/// Warn, once per process, when a default that changes in 1.0 changed the output of a call.
fn warn_default_changes(py: Python<'_>, inliner: &rust_inline::CssInliner<'_>) -> PyResult<()> {
    let changes = inliner.default_changes();
    let mut call = Vec::new();
    if let Some(kept) = changes.keep_uninlined_css {
        call.push(format!("keep_uninlined_css=\"{kept}\""));
    }
    if let Some(link_tags) = changes.link_tags {
        call.push(format!("link_tags=\"{link_tags}\""));
    }
    if call.is_empty() || WARNED_DEFAULT_CHANGES.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    let message = CString::new(format!(
        "This output depends on defaults that change in css-inline 1.0; to keep it, pass `{}`",
        call.join(", ")
    ))?;
    PyErr::warn(
        py,
        &py.get_type::<exceptions::PyFutureWarning>(),
        &message,
        1,
    )
}

/// What happens to `<style>` or `<link>` tags, from its name.
fn tag_handling(name: Option<String>) -> PyResult<Option<rust_inline::TagHandling>> {
    name.map(|name| {
        name.parse()
            .map_err(|error: rust_inline::ParseTagHandlingError| {
                exceptions::PyValueError::new_err(error.to_string())
            })
    })
    .transpose()
}

/// Which CSS that was not inlined stays in the output, from its name.
fn keep_uninlined_css(name: Option<String>) -> PyResult<Option<rust_inline::KeepUninlinedCss>> {
    name.map(|name| {
        name.parse()
            .map_err(|error: rust_inline::ParseKeepUninlinedCssError| {
                exceptions::PyValueError::new_err(error.to_string())
            })
    })
    .transpose()
}

fn node_capacity(capacity: Option<i64>) -> PyResult<usize> {
    capacity.map_or(Ok(32), |capacity| {
        usize::try_from(capacity).map_err(|_| {
            exceptions::PyValueError::new_err("preallocate_node_capacity must not be negative")
        })
    })
}

/// StylesheetCache(size=8)
///
/// An LRU Cache for external stylesheets.
#[pyclass(module = "css_inline", from_py_object)]
#[derive(Clone)]
struct StylesheetCache {
    size: NonZeroUsize,
}

#[pymethods]
impl StylesheetCache {
    #[new]
    #[pyo3(signature = (size=8))]
    fn new(size: i64) -> PyResult<Self> {
        let size = usize::try_from(size)
            .ok()
            .and_then(NonZeroUsize::new)
            .ok_or_else(|| {
                exceptions::PyValueError::new_err("Cache size must be an integer greater than zero")
            })?;
        Ok(StylesheetCache { size })
    }
}

/// Aborts the task when the awaiting Python coroutine is dropped, e.g. on cancellation.
#[cfg(not(target_arch = "wasm32"))]
struct AbortOnDrop<T>(JoinHandle<T>);

#[cfg(not(target_arch = "wasm32"))]
impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Run `future` on the Tokio runtime, which the HTTP client loading stylesheets requires.
#[cfg(not(target_arch = "wasm32"))]
async fn run_on_runtime(
    future: impl Future<Output = rust_inline::Result<String>> + Send + 'static,
) -> PyResult<String> {
    let mut task = AbortOnDrop(pyo3_async_runtimes::tokio::get_runtime().spawn(future));
    match (&mut task.0).await {
        Ok(result) => Ok(result.map_err(InlineErrorWrapper)?),
        Err(error) if error.is_panic() => resume_unwind(error.into_panic()),
        Err(error) => Err(exceptions::PyRuntimeError::new_err(error.to_string())),
    }
}

/// `CSSInliner(*, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=False, base_url=None, load_remote_stylesheets=None, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=None, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Customizable CSS inliner.
#[pyclass(module = "css_inline", frozen)]
struct CSSInliner {
    inner: Arc<rust_inline::CssInliner<'static>>,
}

macro_rules! inliner {
    ($py:expr, $style_tags:expr, $link_tags:expr, $keep_uninlined_css:expr, $inline_style_tags:expr, $keep_style_tags:expr, $keep_link_tags:expr, $keep_at_rules:expr, $minify_css:expr, $base_url:expr, $load_remote_stylesheets:expr, $cache:expr, $extra_css:expr, $preallocate_node_capacity:expr, $remove_inlined_selectors:expr, $css_to_attributes:expr, $apply_width_attributes:expr, $apply_height_attributes:expr, $resolve_css_variables:expr, $media_type:expr, $keep_classes:expr, $remove_unused_at_rules:expr, $keep_ids:expr, $keep_important:expr, $rewrite_urls_against:expr, $template_syntax:expr, $template_delimiters:expr) => {{
        #[allow(deprecated)]
        let mut options = rust_inline::InlineOptions::default()
            .minify_css($minify_css.unwrap_or(false))
            .base_url($crate::parse_url($base_url)?)
            .cache($cache.map(|cache| rust_inline::StylesheetCache::new(cache.size)))
            .extra_css($extra_css.map(Cow::from))
            .preallocate_node_capacity($crate::node_capacity($preallocate_node_capacity)?)
            .css_to_attributes($css_to_attributes.unwrap_or(false))
            .apply_width_attributes($apply_width_attributes.unwrap_or(false))
            .apply_height_attributes($apply_height_attributes.unwrap_or(false))
            .resolve_css_variables($resolve_css_variables.unwrap_or(false))
            .keep_classes($keep_classes.unwrap_or(true))
            .keep_ids($keep_ids.unwrap_or(true))
            .keep_important($keep_important.unwrap_or(true))
            .rewrite_urls_against($crate::parse_base_url($rewrite_urls_against)?)
            .media_type($media_type.map(Cow::Owned))
            .template_syntax($crate::template_syntax(
                $template_syntax,
                $template_delimiters,
            )?);
        #[allow(deprecated)]
        {
            if let Some(value) = $inline_style_tags {
                options = options.inline_style_tags(value);
            }
            if let Some(value) = $keep_style_tags {
                options = options.keep_style_tags(value);
            }
            if let Some(value) = $keep_link_tags {
                options = options.keep_link_tags(value);
            }
            if let Some(value) = $keep_at_rules {
                options = options.keep_at_rules(value);
            }
            if let Some(value) = $load_remote_stylesheets {
                options = options.load_remote_stylesheets(value);
            }
            if let Some(value) = $remove_inlined_selectors {
                options = options.remove_inlined_selectors(value);
            }
            if let Some(value) = $remove_unused_at_rules {
                options = options.remove_unused_at_rules(value);
            }
        }
        if let Some(handling) = $crate::tag_handling($style_tags)? {
            options = options.style_tags(handling);
        }
        if let Some(handling) = $crate::tag_handling($link_tags)? {
            options = options.link_tags(handling);
        }
        if let Some(kept) = $crate::keep_uninlined_css($keep_uninlined_css)? {
            options = options.keep_uninlined_css(kept);
        }
        $crate::warn_deprecated_options(
            $py,
            &options,
            [
                $inline_style_tags,
                $keep_style_tags,
                $remove_inlined_selectors,
                $keep_at_rules,
                $load_remote_stylesheets,
                $keep_link_tags,
                $remove_unused_at_rules,
            ],
            $apply_width_attributes,
            $apply_height_attributes,
        )?;
        rust_inline::CssInliner::new(options)
    }};
}

#[pymethods]
impl CSSInliner {
    #[new]
    #[pyo3(
        signature = (*, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=false, base_url=None, load_remote_stylesheets=None, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=false, apply_width_attributes=None, apply_height_attributes=None, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=None, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)
    )]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        style_tags: Option<String>,
        link_tags: Option<String>,
        keep_uninlined_css: Option<String>,
        inline_style_tags: Option<bool>,
        keep_style_tags: Option<bool>,
        keep_link_tags: Option<bool>,
        keep_at_rules: Option<bool>,
        minify_css: Option<bool>,
        base_url: Option<String>,
        load_remote_stylesheets: Option<bool>,
        cache: Option<StylesheetCache>,
        extra_css: Option<String>,
        preallocate_node_capacity: Option<i64>,
        remove_inlined_selectors: Option<bool>,
        css_to_attributes: Option<bool>,
        apply_width_attributes: Option<bool>,
        apply_height_attributes: Option<bool>,
        resolve_css_variables: Option<bool>,
        media_type: Option<String>,
        keep_classes: Option<bool>,
        remove_unused_at_rules: Option<bool>,
        keep_ids: Option<bool>,
        keep_important: Option<bool>,
        rewrite_urls_against: Option<String>,
        template_syntax: Option<Vec<String>>,
        template_delimiters: Option<Vec<(String, String)>>,
    ) -> PyResult<Self> {
        let inner = inliner!(
            py,
            style_tags,
            link_tags,
            keep_uninlined_css,
            inline_style_tags,
            keep_style_tags,
            keep_link_tags,
            keep_at_rules,
            minify_css,
            base_url,
            load_remote_stylesheets,
            cache,
            extra_css,
            preallocate_node_capacity,
            remove_inlined_selectors,
            css_to_attributes,
            apply_width_attributes,
            apply_height_attributes,
            resolve_css_variables,
            media_type,
            keep_classes,
            remove_unused_at_rules,
            keep_ids,
            keep_important,
            rewrite_urls_against,
            template_syntax,
            template_delimiters
        );
        Ok(CSSInliner {
            inner: Arc::new(inner),
        })
    }

    /// inline(html)
    ///
    /// Inline CSS in the given HTML document
    fn inline(&self, py: Python<'_>, html: String) -> PyResult<String> {
        let inner = Arc::clone(&self.inner);
        let inlined = py
            .detach(move || inner.inline(&html))
            .map_err(InlineErrorWrapper)?;
        warn_default_changes(py, &self.inner)?;
        Ok(inlined)
    }

    /// `inline_fragment(html, css)`
    ///
    /// Inline CSS into the given HTML fragment
    fn inline_fragment(&self, py: Python<'_>, html: String, css: String) -> PyResult<String> {
        let inner = Arc::clone(&self.inner);
        let inlined = py
            .detach(move || inner.inline_fragment(&html, &css))
            .map_err(InlineErrorWrapper)?;
        warn_default_changes(py, &self.inner)?;
        Ok(inlined)
    }

    /// `inline_async(html)`
    ///
    /// Inline CSS in the given HTML document without blocking the event loop.
    /// External stylesheets are fetched concurrently.
    #[cfg(not(target_arch = "wasm32"))]
    async fn inline_async(&self, html: String) -> PyResult<String> {
        let inner = Arc::clone(&self.inner);
        let inlined = run_on_runtime(async move { inner.inline_async(&html).await }).await?;
        Python::attach(|py| warn_default_changes(py, &self.inner))?;
        Ok(inlined)
    }

    /// `inline_fragment_async(html, css)`
    ///
    /// Inline CSS into the given HTML fragment without blocking the event loop.
    /// External stylesheets are fetched concurrently.
    #[cfg(not(target_arch = "wasm32"))]
    async fn inline_fragment_async(&self, html: String, css: String) -> PyResult<String> {
        let inner = Arc::clone(&self.inner);
        let inlined =
            run_on_runtime(async move { inner.inline_fragment_async(&html, &css).await }).await?;
        Python::attach(|py| warn_default_changes(py, &self.inner))?;
        Ok(inlined)
    }

    /// `inline_many(htmls)`
    ///
    /// Inline CSS in multiple HTML documents
    fn inline_many(&self, py: Python<'_>, htmls: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        inline_many_impl(py, &Arc::clone(&self.inner), htmls)
    }

    /// `inline_many_fragments(htmls, css)`
    ///
    /// Inline CSS in multiple HTML documents
    fn inline_many_fragments(
        &self,
        py: Python<'_>,
        htmls: &Bound<'_, PyAny>,
        css: String,
    ) -> PyResult<Vec<String>> {
        inline_many_fragments_impl(py, &Arc::clone(&self.inner), htmls, css)
    }
}

/// `inline(html, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=False, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=None, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in the given HTML document
#[pyfunction]
#[pyo3(
    signature = (html, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=false, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=false, apply_width_attributes=None, apply_height_attributes=None, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=None, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline(
    py: Python<'_>,
    html: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    remove_inlined_selectors: Option<bool>,
    css_to_attributes: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
) -> PyResult<String> {
    let inliner = inliner!(
        py,
        style_tags,
        link_tags,
        keep_uninlined_css,
        inline_style_tags,
        keep_style_tags,
        keep_link_tags,
        keep_at_rules,
        minify_css,
        base_url,
        load_remote_stylesheets,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        remove_inlined_selectors,
        css_to_attributes,
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        keep_important,
        rewrite_urls_against,
        template_syntax,
        template_delimiters
    );
    let inliner = &inliner;
    let output = py
        .detach(move || inliner.inline(&html))
        .map_err(InlineErrorWrapper)?;
    warn_default_changes(py, inliner)?;
    Ok(output)
}

/// `inline_fragment(html, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=False, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=None, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in the given HTML fragment
#[pyfunction]
#[pyo3(
    signature = (html, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=false, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=false, apply_width_attributes=None, apply_height_attributes=None, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=None, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_fragment(
    py: Python<'_>,
    html: String,
    css: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    remove_inlined_selectors: Option<bool>,
    css_to_attributes: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
) -> PyResult<String> {
    let inliner = inliner!(
        py,
        style_tags,
        link_tags,
        keep_uninlined_css,
        inline_style_tags,
        keep_style_tags,
        keep_link_tags,
        keep_at_rules,
        minify_css,
        base_url,
        load_remote_stylesheets,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        remove_inlined_selectors,
        css_to_attributes,
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        keep_important,
        rewrite_urls_against,
        template_syntax,
        template_delimiters
    );
    let inliner = &inliner;
    let output = py
        .detach(move || inliner.inline_fragment(&html, &css))
        .map_err(InlineErrorWrapper)?;
    warn_default_changes(py, inliner)?;
    Ok(output)
}

/// `inline_many(htmls, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=False, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=None, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in multiple HTML documents
#[pyfunction]
#[pyo3(
    signature = (htmls, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=false, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=false, apply_width_attributes=None, apply_height_attributes=None, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=None, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many(
    py: Python<'_>,
    htmls: &Bound<'_, PyAny>,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    remove_inlined_selectors: Option<bool>,
    css_to_attributes: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
) -> PyResult<Vec<String>> {
    let inliner = inliner!(
        py,
        style_tags,
        link_tags,
        keep_uninlined_css,
        inline_style_tags,
        keep_style_tags,
        keep_link_tags,
        keep_at_rules,
        minify_css,
        base_url,
        load_remote_stylesheets,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        remove_inlined_selectors,
        css_to_attributes,
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        keep_important,
        rewrite_urls_against,
        template_syntax,
        template_delimiters
    );
    inline_many_impl(py, &inliner, htmls)
}

fn extract_htmls(htmls: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
    // A `str` is iterable too, but its characters are not documents
    if htmls.is_instance_of::<PyString>() {
        return Err(exceptions::PyTypeError::new_err(
            "`htmls` must be an iterable of strings, not a string",
        ));
    }
    htmls
        .try_iter()?
        .map(|html| html?.extract::<String>())
        .collect()
}

fn inline_many_impl(
    py: Python<'_>,
    inliner: &rust_inline::CssInliner<'_>,
    htmls: &Bound<'_, PyAny>,
) -> PyResult<Vec<String>> {
    let htmls = extract_htmls(htmls)?;
    let results = py.detach(move || htmls.par_iter().map(|html| inliner.inline(html)).collect());
    let output = collect_batch(results)?;
    warn_default_changes(py, inliner)?;
    Ok(output)
}

/// `inline_many_fragments(htmls, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=False, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=None, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in multiple HTML fragments
#[pyfunction]
#[pyo3(
    signature = (htmls, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, inline_style_tags=None, keep_style_tags=None, keep_link_tags=None, keep_at_rules=None, minify_css=false, base_url=None, load_remote_stylesheets=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=None, css_to_attributes=false, apply_width_attributes=None, apply_height_attributes=None, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=None, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many_fragments(
    py: Python<'_>,
    htmls: &Bound<'_, PyAny>,
    css: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    remove_inlined_selectors: Option<bool>,
    css_to_attributes: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
) -> PyResult<Vec<String>> {
    let inliner = inliner!(
        py,
        style_tags,
        link_tags,
        keep_uninlined_css,
        inline_style_tags,
        keep_style_tags,
        keep_link_tags,
        keep_at_rules,
        minify_css,
        base_url,
        load_remote_stylesheets,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        remove_inlined_selectors,
        css_to_attributes,
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        keep_important,
        rewrite_urls_against,
        template_syntax,
        template_delimiters
    );
    inline_many_fragments_impl(py, &inliner, htmls, css)
}

fn inline_many_fragments_impl(
    py: Python<'_>,
    inliner: &rust_inline::CssInliner<'_>,
    htmls: &Bound<'_, PyAny>,
    css: String,
) -> PyResult<Vec<String>> {
    let htmls = extract_htmls(htmls)?;
    let results = py.detach(move || {
        htmls
            .par_iter()
            .map(|html| inliner.inline_fragment(html, &css))
            .collect()
    });
    let output = collect_batch(results)?;
    warn_default_changes(py, inliner)?;
    Ok(output)
}

/// Fast CSS inlining written in Rust
#[pymodule]
fn css_inline(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<CSSInliner>()?;
    module.add_class::<StylesheetCache>()?;
    for function in [
        wrap_pyfunction!(inline, module)?,
        wrap_pyfunction!(inline_fragment, module)?,
        wrap_pyfunction!(inline_many, module)?,
        wrap_pyfunction!(inline_many_fragments, module)?,
    ] {
        // The extension is installed as `css_inline.css_inline` and re-exported by the package
        function.setattr("__module__", "css_inline")?;
        module.add_function(function)?;
    }
    module.add("InlineError", py.get_type::<InlineError>())?;
    module.add(
        "MissingStylesheetError",
        py.get_type::<MissingStylesheetError>(),
    )?;
    module.add("IoError", py.get_type::<IoError>())?;
    module.add("NetworkError", py.get_type::<NetworkError>())?;
    module.add(
        "UnsupportedFragmentOptionError",
        py.get_type::<UnsupportedFragmentOptionError>(),
    )?;
    module.add("InvalidUrlError", py.get_type::<InvalidUrlError>())?;
    Ok(())
}
