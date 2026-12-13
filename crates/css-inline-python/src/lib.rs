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
use pyo3::{create_exception, exceptions, prelude::*, types::PyList, wrap_pyfunction};
use rayon::prelude::*;
#[macro_use]
extern crate pyo3_built;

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

impl From<InlineErrorWrapper> for PyErr {
    fn from(error: InlineErrorWrapper) -> Self {
        let message = error.0.to_string();
        match error.0 {
            rust_inline::InlineError::MissingStyleSheet { .. } => {
                MissingStylesheetError::new_err(message)
            }
            rust_inline::InlineError::Io(_) => IoError::new_err(message),
            rust_inline::InlineError::Network { .. } => NetworkError::new_err(message),
            rust_inline::InlineError::UnsupportedFragmentOption => {
                UnsupportedFragmentOptionError::new_err(message)
            }
        }
    }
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

/// StylesheetCache(size=8)
///
/// An LRU Cache for external stylesheets.
#[pyclass(from_py_object)]
#[derive(Clone)]
struct StylesheetCache {
    size: NonZeroUsize,
}

#[pymethods]
impl StylesheetCache {
    #[new]
    #[pyo3(signature = (size))]
    fn new(size: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let size = if let Some(size) = size {
            const ERROR_MESSAGE: &str = "Cache size must be an integer greater than zero";
            let size = size
                .extract::<usize>()
                .map_err(|_| InlineError::new_err(ERROR_MESSAGE))?;
            NonZeroUsize::new(size).ok_or_else(|| InlineError::new_err(ERROR_MESSAGE))?
        } else {
            NonZeroUsize::new(8).expect("8 is not zero")
        };
        Ok(StylesheetCache { size })
    }
}

/// `CSSInliner(inline_style_tags=True, keep_style_tags=False, keep_link_tags=False, keep_at_rules=False, minify_css=False, base_url=None, load_remote_stylesheets=True, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=False, keep_ids=True, rewrite_urls_against=None)`
///
/// Customizable CSS inliner.
#[pyclass]
struct CSSInliner {
    inner: Arc<rust_inline::CssInliner<'static>>,
}

macro_rules! inliner {
    ($inline_style_tags:expr, $keep_style_tags:expr, $keep_link_tags:expr, $keep_at_rules:expr, $minify_css:expr, $base_url:expr, $load_remote_stylesheets:expr, $cache:expr, $extra_css:expr, $preallocate_node_capacity:expr, $remove_inlined_selectors:expr, $apply_width_attributes:expr, $apply_height_attributes:expr, $resolve_css_variables:expr, $media_type:expr, $keep_classes:expr, $remove_unused_at_rules:expr, $keep_ids:expr, $rewrite_urls_against:expr) => {{
        let options = rust_inline::InlineOptions::default()
            .inline_style_tags($inline_style_tags.unwrap_or(true))
            .keep_style_tags($keep_style_tags.unwrap_or(false))
            .keep_link_tags($keep_link_tags.unwrap_or(false))
            .keep_at_rules($keep_at_rules.unwrap_or(false))
            .minify_css($minify_css.unwrap_or(false))
            .base_url($crate::parse_url($base_url)?)
            .load_remote_stylesheets($load_remote_stylesheets.unwrap_or(true))
            .cache($cache.map(|cache| rust_inline::StylesheetCache::new(cache.size)))
            .extra_css($extra_css.map(Cow::from))
            .preallocate_node_capacity($preallocate_node_capacity.unwrap_or(32))
            .remove_inlined_selectors($remove_inlined_selectors.unwrap_or(false))
            .apply_width_attributes($apply_width_attributes.unwrap_or(false))
            .apply_height_attributes($apply_height_attributes.unwrap_or(false))
            .resolve_css_variables($resolve_css_variables.unwrap_or(false))
            .keep_classes($keep_classes.unwrap_or(true))
            .remove_unused_at_rules($remove_unused_at_rules.unwrap_or(false))
            .keep_ids($keep_ids.unwrap_or(true))
            .rewrite_urls_against($crate::parse_base_url($rewrite_urls_against)?)
            .media_type($media_type.map(Cow::Owned));
        rust_inline::CssInliner::new(options)
    }};
}

#[pymethods]
impl CSSInliner {
    #[new]
    #[pyo3(
        signature = (inline_style_tags=true, keep_style_tags=false, keep_link_tags=false, keep_at_rules=false, minify_css=false, base_url=None, load_remote_stylesheets=true, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=false, apply_width_attributes=false, apply_height_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=false, keep_ids=true, rewrite_urls_against=None)
    )]
    #[allow(clippy::too_many_arguments)]
    fn new(
        inline_style_tags: Option<bool>,
        keep_style_tags: Option<bool>,
        keep_link_tags: Option<bool>,
        keep_at_rules: Option<bool>,
        minify_css: Option<bool>,
        base_url: Option<String>,
        load_remote_stylesheets: Option<bool>,
        cache: Option<StylesheetCache>,
        extra_css: Option<String>,
        preallocate_node_capacity: Option<usize>,
        remove_inlined_selectors: Option<bool>,
        apply_width_attributes: Option<bool>,
        apply_height_attributes: Option<bool>,
        resolve_css_variables: Option<bool>,
        media_type: Option<String>,
        keep_classes: Option<bool>,
        remove_unused_at_rules: Option<bool>,
        keep_ids: Option<bool>,
        rewrite_urls_against: Option<String>,
    ) -> PyResult<Self> {
        let inner = inliner!(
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
            apply_width_attributes,
            apply_height_attributes,
            resolve_css_variables,
            media_type,
            keep_classes,
            remove_unused_at_rules,
            keep_ids,
            rewrite_urls_against
        );
        Ok(CSSInliner {
            inner: Arc::new(inner),
        })
    }

    /// inline(html)
    ///
    /// Inline CSS in the given HTML document
    #[pyo3(text_signature = "(html)")]
    fn inline(&self, html: &str) -> PyResult<String> {
        Ok(self.inner.inline(html).map_err(InlineErrorWrapper)?)
    }

    /// `inline_fragment(html, css)`
    ///
    /// Inline CSS into the given HTML fragment
    #[pyo3(text_signature = "(html, css)")]
    fn inline_fragment(&self, html: &str, css: &str) -> PyResult<String> {
        Ok(self
            .inner
            .inline_fragment(html, css)
            .map_err(InlineErrorWrapper)?)
    }

    /// `inline_async(html)`
    ///
    /// Inline CSS in the given HTML document without blocking the event loop.
    /// External stylesheets are fetched concurrently.
    #[cfg(not(target_arch = "wasm32"))]
    #[pyo3(text_signature = "(html)")]
    fn inline_async<'py>(&self, py: Python<'py>, html: String) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(inner
                .inline_async(&html)
                .await
                .map_err(InlineErrorWrapper)?)
        })
    }

    /// `inline_fragment_async(html, css)`
    ///
    /// Inline CSS into the given HTML fragment without blocking the event loop.
    /// External stylesheets are fetched concurrently.
    #[cfg(not(target_arch = "wasm32"))]
    #[pyo3(text_signature = "(html, css)")]
    fn inline_fragment_async<'py>(
        &self,
        py: Python<'py>,
        html: String,
        css: String,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(inner
                .inline_fragment_async(&html, &css)
                .await
                .map_err(InlineErrorWrapper)?)
        })
    }

    /// `inline_many(htmls)`
    ///
    /// Inline CSS in multiple HTML documents
    #[pyo3(text_signature = "(htmls)")]
    fn inline_many(&self, htmls: &Bound<'_, PyList>) -> PyResult<Vec<String>> {
        inline_many_impl(&self.inner, htmls)
    }

    /// `inline_many_fragments(htmls, css)`
    ///
    /// Inline CSS in multiple HTML documents
    #[pyo3(text_signature = "(htmls, css)")]
    fn inline_many_fragments(&self, htmls: &Bound<'_, PyList>, css: &str) -> PyResult<Vec<String>> {
        inline_many_fragments_impl(&self.inner, htmls, css)
    }
}

/// `inline(html, inline_style_tags=True, keep_style_tags=False, keep_link_tags=False, keep_at_rules=False, minify_css=False, base_url=None, load_remote_stylesheets=True, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=False, keep_ids=True, rewrite_urls_against=None)`
///
/// Inline CSS in the given HTML document
#[pyfunction]
#[pyo3(
    signature = (html, inline_style_tags=true, keep_style_tags=false, keep_link_tags=false, keep_at_rules=false, minify_css=false, base_url=None, load_remote_stylesheets=true, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=false, apply_width_attributes=false, apply_height_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=false, keep_ids=true, rewrite_urls_against=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline(
    html: &str,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    cache: Option<StylesheetCache>,
    extra_css: Option<&str>,
    preallocate_node_capacity: Option<usize>,
    remove_inlined_selectors: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    rewrite_urls_against: Option<String>,
) -> PyResult<String> {
    let inliner = inliner!(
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
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        rewrite_urls_against
    );
    Ok(inliner.inline(html).map_err(InlineErrorWrapper)?)
}

/// `inline_fragment(html, css, inline_style_tags=True, keep_style_tags=False, keep_link_tags=False, keep_at_rules=False, minify_css=False, base_url=None, load_remote_stylesheets=True, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=False, keep_ids=True, rewrite_urls_against=None)`
///
/// Inline CSS in the given HTML fragment
#[pyfunction]
#[pyo3(
    signature = (html, css, inline_style_tags=true, keep_style_tags=false, keep_link_tags=false, keep_at_rules=false, minify_css=false, base_url=None, load_remote_stylesheets=true, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=false, apply_width_attributes=false, apply_height_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=false, keep_ids=true, rewrite_urls_against=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_fragment(
    html: &str,
    css: &str,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    cache: Option<StylesheetCache>,
    extra_css: Option<&str>,
    preallocate_node_capacity: Option<usize>,
    remove_inlined_selectors: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    rewrite_urls_against: Option<String>,
) -> PyResult<String> {
    let inliner = inliner!(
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
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        rewrite_urls_against
    );
    Ok(inliner
        .inline_fragment(html, css)
        .map_err(InlineErrorWrapper)?)
}

/// `inline_many(htmls, inline_style_tags=True, keep_style_tags=False, keep_link_tags=False, keep_at_rules=False, minify_css=False, base_url=None, load_remote_stylesheets=True, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=False, keep_ids=True, rewrite_urls_against=None)`
///
/// Inline CSS in multiple HTML documents
#[pyfunction]
#[pyo3(
    signature = (htmls, inline_style_tags=true, keep_style_tags=false, keep_link_tags=false, keep_at_rules=false, minify_css=false, base_url=None, load_remote_stylesheets=true, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=false, apply_width_attributes=false, apply_height_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=false, keep_ids=true, rewrite_urls_against=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many(
    htmls: &Bound<'_, PyList>,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    cache: Option<StylesheetCache>,
    extra_css: Option<&str>,
    preallocate_node_capacity: Option<usize>,
    remove_inlined_selectors: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    rewrite_urls_against: Option<String>,
) -> PyResult<Vec<String>> {
    let inliner = inliner!(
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
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        rewrite_urls_against
    );
    inline_many_impl(&inliner, htmls)
}

fn inline_many_impl(
    inliner: &rust_inline::CssInliner<'_>,
    htmls: &Bound<'_, PyList>,
) -> PyResult<Vec<String>> {
    // Extract strings from the list. It will fail if there is any non-string value
    let extracted: Result<Vec<_>, _> = htmls.iter().map(|h| h.extract::<String>()).collect();
    let output: Result<Vec<_>, _> = extracted?
        .par_iter()
        .map(|html| inliner.inline(html))
        .collect();
    Ok(output.map_err(InlineErrorWrapper)?)
}

/// `inline_many_fragments(htmls, css, inline_style_tags=True, keep_style_tags=False, keep_link_tags=False, keep_at_rules=False, minify_css=False, base_url=None, load_remote_stylesheets=True, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=False, apply_width_attributes=False, apply_height_attributes=False, resolve_css_variables=False, media_type=None, keep_classes=True, remove_unused_at_rules=False, keep_ids=True, rewrite_urls_against=None)`
///
/// Inline CSS in multiple HTML fragments
#[pyfunction]
#[pyo3(
    signature = (htmls, css, inline_style_tags=true, keep_style_tags=false, keep_link_tags=false, keep_at_rules=false, minify_css=false, base_url=None, load_remote_stylesheets=true, cache=None, extra_css=None, preallocate_node_capacity=32, remove_inlined_selectors=false, apply_width_attributes=false, apply_height_attributes=false, resolve_css_variables=false, media_type=None, keep_classes=true, remove_unused_at_rules=false, keep_ids=true, rewrite_urls_against=None)
)]
#[allow(clippy::too_many_arguments)]
fn inline_many_fragments(
    htmls: &Bound<'_, PyList>,
    css: &str,
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    minify_css: Option<bool>,
    base_url: Option<String>,
    load_remote_stylesheets: Option<bool>,
    cache: Option<StylesheetCache>,
    extra_css: Option<&str>,
    preallocate_node_capacity: Option<usize>,
    remove_inlined_selectors: Option<bool>,
    apply_width_attributes: Option<bool>,
    apply_height_attributes: Option<bool>,
    resolve_css_variables: Option<bool>,
    media_type: Option<String>,
    keep_classes: Option<bool>,
    remove_unused_at_rules: Option<bool>,
    keep_ids: Option<bool>,
    rewrite_urls_against: Option<String>,
) -> PyResult<Vec<String>> {
    let inliner = inliner!(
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
        apply_width_attributes,
        apply_height_attributes,
        resolve_css_variables,
        media_type,
        keep_classes,
        remove_unused_at_rules,
        keep_ids,
        rewrite_urls_against
    );
    inline_many_fragments_impl(&inliner, htmls, css)
}

fn inline_many_fragments_impl(
    inliner: &rust_inline::CssInliner<'_>,
    htmls: &Bound<'_, PyList>,
    css: &str,
) -> PyResult<Vec<String>> {
    // Extract strings from the list. It will fail if there is any non-string value
    let extracted: Result<Vec<_>, _> = htmls.iter().map(|h| h.extract::<String>()).collect();
    let output: Result<Vec<_>, _> = extracted?
        .par_iter()
        .map(|html| inliner.inline_fragment(html, css))
        .collect();
    Ok(output.map_err(InlineErrorWrapper)?)
}

#[allow(dead_code, clippy::doc_markdown, clippy::needless_raw_string_hashes)]
mod build {
    include!(concat!(env!("OUT_DIR"), "/built.rs"));
}

/// Fast CSS inlining written in Rust
#[pymodule]
fn css_inline(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<CSSInliner>()?;
    module.add_class::<StylesheetCache>()?;
    module.add_wrapped(wrap_pyfunction!(inline))?;
    module.add_wrapped(wrap_pyfunction!(inline_fragment))?;
    module.add_wrapped(wrap_pyfunction!(inline_many))?;
    module.add_wrapped(wrap_pyfunction!(inline_many_fragments))?;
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
    module.add("__build__", pyo3_built::pyo3_built!(py, build))?;
    Ok(())
}
