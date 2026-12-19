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
use std::{borrow::Cow, num::NonZeroUsize, sync::Arc};

use ::css_inline as rust_inline;
use pyo3::{
    create_exception, exceptions,
    prelude::*,
    types::{PyDict, PyString},
    wrap_pyfunction,
};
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
    InvalidUrlError,
    InlineError,
    "`base_url` or `rewrite_urls_against` is not a valid URL"
);

struct InlineErrorWrapper(rust_inline::InlineError);

impl InlineErrorWrapper {
    fn with_message(&self, message: String) -> PyErr {
        match self.0 {
            rust_inline::InlineError::MissingStylesheet { .. } => {
                MissingStylesheetError::new_err(message)
            }
            rust_inline::InlineError::Io(_) => IoError::new_err(message),
            rust_inline::InlineError::Network { .. } => NetworkError::new_err(message),
            rust_inline::InlineError::UnusedLoadingOptions { .. } => InlineError::new_err(message),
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

/// Options without a keyword argument, with what to pass in their place.
const REMOVED_OPTIONS: [(&str, &str); 9] = [
    ("inline_style_tags", "`style_tags`"),
    (
        "keep_style_tags",
        "`style_tags=\"keep\"`, or `keep_uninlined_css=\"all\"` with inlining",
    ),
    ("keep_link_tags", "`link_tags=\"keep\"`"),
    ("keep_at_rules", "`keep_uninlined_css=\"at_rules\"`"),
    ("load_remote_stylesheets", "`link_tags`"),
    ("remove_inlined_selectors", "`keep_uninlined_css=\"all\"`"),
    (
        "remove_unused_at_rules",
        "`keep_uninlined_css=\"used_at_rules\"` or `keep_uninlined_css=\"used\"`",
    ),
    ("apply_width_attributes", "`css_to_attributes`"),
    ("apply_height_attributes", "`css_to_attributes`"),
];

/// Reject keyword arguments that are not options, naming the replacement of a removed option.
fn reject_unknown_options(function: &str, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<()> {
    let Some((name, _)) = kwargs.and_then(|kwargs| kwargs.iter().next()) else {
        return Ok(());
    };
    let name = name.extract::<String>()?;
    let message = match REMOVED_OPTIONS.iter().find(|(removed, _)| *removed == name) {
        Some((_, replacement)) => format!("`{name}` was removed; use {replacement}"),
        None => format!("{function}() got an unexpected keyword argument '{name}'"),
    };
    Err(exceptions::PyTypeError::new_err(message))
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

/// `CSSInliner(*, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=False, base_url=None, cache=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Customizable CSS inliner.
#[pyclass(module = "css_inline", frozen)]
struct CSSInliner {
    inner: Arc<rust_inline::CssInliner<'static>>,
}

macro_rules! inliner {
    ($style_tags:expr, $link_tags:expr, $keep_uninlined_css:expr, $minify_css:expr, $base_url:expr, $cache:expr, $extra_css:expr, $preallocate_node_capacity:expr, $css_to_attributes:expr, $resolve_css_variables:expr, $media_type:expr, $keep_classes:expr, $keep_ids:expr, $keep_important:expr, $rewrite_urls_against:expr, $template_syntax:expr, $template_delimiters:expr) => {{
        let mut options = rust_inline::InlineOptions::default()
            .minify_css($minify_css.unwrap_or(false))
            .base_url($crate::parse_url($base_url)?)
            .cache($cache.map(|cache| rust_inline::StylesheetCache::new(cache.size)))
            .extra_css($extra_css.map(Cow::from))
            .preallocate_node_capacity($crate::node_capacity($preallocate_node_capacity)?)
            .css_to_attributes($css_to_attributes.unwrap_or(false))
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
        if let Some(handling) = $crate::tag_handling($style_tags)? {
            options = options.style_tags(handling);
        }
        if let Some(handling) = $crate::tag_handling($link_tags)? {
            options = options.link_tags(handling);
        }
        if let Some(kept) = $crate::keep_uninlined_css($keep_uninlined_css)? {
            options = options.keep_uninlined_css(kept);
        }
        rust_inline::CssInliner::new(options)
    }};
}

#[pymethods]
impl CSSInliner {
    #[new]
    #[pyo3(
        signature = (*, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=false, base_url=None, cache=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None, **kwargs)
    )]
    #[allow(clippy::too_many_arguments)]
    fn new(
        style_tags: Option<String>,
        link_tags: Option<String>,
        keep_uninlined_css: Option<String>,
        minify_css: Option<bool>,
        base_url: Option<String>,
        cache: Option<StylesheetCache>,
        extra_css: Option<String>,
        preallocate_node_capacity: Option<i64>,
        css_to_attributes: Option<bool>,
        resolve_css_variables: Option<bool>,
        media_type: Option<String>,
        keep_classes: Option<bool>,
        keep_ids: Option<bool>,
        keep_important: Option<bool>,
        rewrite_urls_against: Option<String>,
        template_syntax: Option<Vec<String>>,
        template_delimiters: Option<Vec<(String, String)>>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        reject_unknown_options("CSSInliner.__new__", kwargs)?;
        let inner = inliner!(
            style_tags,
            link_tags,
            keep_uninlined_css,
            minify_css,
            base_url,
            cache,
            extra_css,
            preallocate_node_capacity,
            css_to_attributes,
            resolve_css_variables,
            media_type,
            keep_classes,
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

/// `inline(html, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=False, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in the given HTML document
#[pyfunction]
#[pyo3(
    signature = (html, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=false, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None, **kwargs)
)]
#[allow(clippy::too_many_arguments)]
fn inline(
    py: Python<'_>,
    html: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    css_to_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<String> {
    reject_unknown_options("inline", kwargs)?;
    let inliner = inliner!(
        style_tags,
        link_tags,
        keep_uninlined_css,
        minify_css,
        base_url,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        css_to_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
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
    Ok(output)
}

/// `inline_fragment(html, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=False, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in the given HTML fragment
#[pyfunction]
#[pyo3(
    signature = (html, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=false, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None, **kwargs)
)]
#[allow(clippy::too_many_arguments)]
fn inline_fragment(
    py: Python<'_>,
    html: String,
    css: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    css_to_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<String> {
    reject_unknown_options("inline_fragment", kwargs)?;
    let inliner = inliner!(
        style_tags,
        link_tags,
        keep_uninlined_css,
        minify_css,
        base_url,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        css_to_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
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
    Ok(output)
}

/// `inline_many(htmls, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=False, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in multiple HTML documents
#[pyfunction]
#[pyo3(
    signature = (htmls, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=false, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None, **kwargs)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many(
    py: Python<'_>,
    htmls: &Bound<'_, PyAny>,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    css_to_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Vec<String>> {
    reject_unknown_options("inline_many", kwargs)?;
    let inliner = inliner!(
        style_tags,
        link_tags,
        keep_uninlined_css,
        minify_css,
        base_url,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        css_to_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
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
    Ok(output)
}

/// `inline_many_fragments(htmls, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=False, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, keep_ids=True, keep_important=True, rewrite_urls_against=None, template_syntax=None, template_delimiters=None)`
///
/// Inline CSS in multiple HTML fragments
#[pyfunction]
#[pyo3(
    signature = (htmls, css, *, style_tags=None, link_tags=None, keep_uninlined_css=None, minify_css=false, base_url=None, extra_css=None, preallocate_node_capacity=32, css_to_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, keep_ids=true, keep_important=true, rewrite_urls_against=None, template_syntax=None, template_delimiters=None, **kwargs)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many_fragments(
    py: Python<'_>,
    htmls: &Bound<'_, PyAny>,
    css: String,
    style_tags: Option<String>,
    link_tags: Option<String>,
    keep_uninlined_css: Option<String>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    extra_css: Option<String>,
    preallocate_node_capacity: Option<i64>,
    css_to_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    keep_ids: Option<bool>,
    keep_important: Option<bool>,
    rewrite_urls_against: Option<String>,
    template_syntax: Option<Vec<String>>,
    template_delimiters: Option<Vec<(String, String)>>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Vec<String>> {
    reject_unknown_options("inline_many_fragments", kwargs)?;
    let inliner = inliner!(
        style_tags,
        link_tags,
        keep_uninlined_css,
        minify_css,
        base_url,
        None::<StylesheetCache>,
        extra_css,
        preallocate_node_capacity,
        css_to_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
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
    module.add("InvalidUrlError", py.get_type::<InvalidUrlError>())?;
    Ok(())
}
