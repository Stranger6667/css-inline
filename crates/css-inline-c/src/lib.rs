use css_inline::{InlineError, InlineOptions, Url};
use libc::{c_char, size_t};
use std::{borrow::Cow, cmp, ffi::CStr, io::Write, num::NonZeroUsize, ptr};

/// Result of CSS inlining operations
#[repr(C)]
pub enum CssResult {
    /// No error.
    Ok,
    /// Missing a stylesheet file.
    MissingStylesheet,
    /// When loading a remote stylesheet, the file is not available.
    RemoteStylesheetNotAvailable,
    /// Error in the IO layer. This error also happens when the output array is too small to fit
    /// the inlined CSS.
    IoError,
    /// Options pointer, `out` pointer or inliner handle is null.
    NullOptions,
    /// Invalid base_url or rewrite_urls_against parameter.
    InvalidUrl,
    /// Invalid extra_css parameter.
    InvalidExtraCss,
    /// Input string not in UTF-8.
    InvalidInputString,
    /// Invalid cache size.
    InvalidCacheSize,
    /// Invalid media_type parameter.
    InvalidMediaType,
    /// Option that is not supported for fragment inlining.
    UnsupportedFragmentOption,
    /// A remote stylesheet is not in the cache while offline mode is enabled.
    StylesheetNotCached,
}

impl From<InlineError> for CssResult {
    fn from(value: InlineError) -> Self {
        match value {
            InlineError::Io(_) => CssResult::IoError,
            InlineError::Network { .. } => CssResult::RemoteStylesheetNotAvailable,
            InlineError::MissingStyleSheet { .. } => CssResult::MissingStylesheet,
            InlineError::UnsupportedFragmentOption => CssResult::UnsupportedFragmentOption,
            InlineError::StylesheetNotCached { .. } => CssResult::StylesheetNotCached,
        }
    }
}

// must be public because the impl From<&CssInlinerOptions> for InlineOptions would leak this type
/// Error to convert to CssResult later
/// cbindgen:ignore
pub enum InlineOptionsError {
    /// Invalid base_url or rewrite_urls_against parameter.
    InvalidUrl,
    /// Invalid extra_css parameter.
    InvalidExtraCss,
    /// Invalid cache size.
    InvalidCacheSize,
    /// Invalid media_type parameter.
    InvalidMediaType,
}

/// An LRU Cache for external stylesheets.
#[repr(C)]
pub struct StylesheetCache {
    /// Cache size.
    size: size_t,
}

/// @brief Creates an instance of StylesheetCache.
/// @return a StylesheetCache struct
#[unsafe(no_mangle)]
pub extern "C" fn css_inliner_stylesheet_cache(size: size_t) -> StylesheetCache {
    StylesheetCache { size }
}

/// Configuration options for CSS inlining process.
#[repr(C)]
pub struct CssInlinerOptions {
    /// Whether to inline CSS from "style" tags.
    pub inline_style_tags: bool,
    /// Keep "style" tags after inlining.
    pub keep_style_tags: bool,
    /// Keep "link" tags after inlining.
    pub keep_link_tags: bool,
    /// Keep "at-rules" after inlining.
    pub keep_at_rules: bool,
    /// Whether remote stylesheets should be loaded or not.
    pub load_remote_stylesheets: bool,
    /// Cache for external stylesheets.
    pub cache: *const StylesheetCache,
    /// Used for loading external stylesheets via relative URLs.
    pub base_url: *const c_char,
    /// Additional CSS to inline.
    pub extra_css: *const c_char,
    /// Pre-allocate capacity for HTML nodes during parsing.
    /// It can improve performance when you have an estimate of the number of nodes in your HTML document.
    pub preallocate_node_capacity: size_t,
    /// Remove trailing semicolons and spaces between properties and values.
    pub minify_css: bool,
    /// Remove selectors that were successfully inlined from inline `<style>` blocks.
    pub remove_inlined_selectors: bool,
    /// Apply `width` HTML attributes from CSS `width` properties on supported elements.
    pub apply_width_attributes: bool,
    /// Apply `height` HTML attributes from CSS `height` properties on supported elements.
    pub apply_height_attributes: bool,
    /// Substitute `var()` references with the values of the custom properties they refer to
    /// and drop the `--*` declarations from the inlined styles.
    pub resolve_css_variables: bool,
    /// Inline rules from `@media` blocks that apply to this media type, e.g. `print`.
    /// Queries with media features, such as `(min-width: 600px)`, never apply.
    pub media_type: *const c_char,
    /// Keep `class` attributes in the output.
    pub keep_classes: bool,
    /// Remove rules that match no element from the conditional at-rules (`@media`, `@supports`, ...) kept in the output.
    pub remove_unused_at_rules: bool,
    /// Keep `id` attributes in the output.
    pub keep_ids: bool,
    /// Rewrite relative URLs to absolute ones against this base.
    pub rewrite_urls_against: *const c_char,
    /// Load remote stylesheets only from the cache and fail on any missing from it.
    pub offline: bool,
}

macro_rules! inliner {
    ($options:expr) => {
        css_inline::CssInliner::new(
            match InlineOptions::try_from(match unsafe { $options.as_ref() } {
                Some(ptr) => ptr,
                None => return CssResult::NullOptions,
            }) {
                Ok(inline_options) => inline_options,
                Err(e) => return CssResult::from(e),
            },
        )
    };
}

macro_rules! to_str {
    ($input:expr) => {
        match unsafe { CStr::from_ptr($input) }.to_str() {
            Ok(val) => val,
            Err(_) => return CssResult::InvalidInputString,
        }
    };
}

/// @brief Inline CSS from @p input & write the result to @p output with @p options.
/// @param options configuration for the inliner.
/// @param input html to inline.
/// @param output buffer to save the inlined CSS.
/// @param output_size size of @p output in bytes.
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inline_to(
    options: *const CssInlinerOptions,
    input: *const c_char,
    output: *mut c_char,
    output_size: size_t,
) -> CssResult {
    let inliner = inliner!(options);
    let html = to_str!(input);
    let mut buffer = CBuffer::new(output, output_size);
    if let Err(e) = inliner.inline_to(html, &mut buffer) {
        return e.into();
    };
    buffer.terminate()
}

/// @brief Inline CSS @p fragment into @p input & write the result to @p output with @p options.
/// @param options configuration for the inliner.
/// @param input html to inline.
/// @param css css to inline.
/// @param output buffer to save the inlined CSS.
/// @param output_size size of @p output in bytes.
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inline_fragment_to(
    options: *const CssInlinerOptions,
    input: *const c_char,
    css: *const c_char,
    output: *mut c_char,
    output_size: size_t,
) -> CssResult {
    let inliner = inliner!(options);
    let html = to_str!(input);
    let css = to_str!(css);
    let mut buffer = CBuffer::new(output, output_size);
    if let Err(e) = inliner.inline_fragment_to(html, css, &mut buffer) {
        return e.into();
    };
    buffer.terminate()
}

/// Inliner built once from CssInlinerOptions and reused across calls.
/// One handle can be used from several threads at once.
pub struct CssInliner(css_inline::CssInliner<'static>);

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CssInliner>();
};

/// @brief Create an inliner from @p options and store it in @p out.
/// @param options configuration for the inliner. The inliner copies what it needs from it.
/// @param out receives the inliner, or NULL on error. Release it with css_inliner_free.
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_new(
    options: *const CssInlinerOptions,
    out: *mut *mut CssInliner,
) -> CssResult {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return CssResult::NullOptions;
    };
    *out = ptr::null_mut();
    let Some(options) = (unsafe { options.as_ref() }) else {
        return CssResult::NullOptions;
    };
    let inline_options = match InlineOptions::try_from(options) {
        Ok(inline_options) => inline_options,
        Err(error) => return error.into(),
    };
    *out = Box::into_raw(Box::new(CssInliner(css_inline::CssInliner::new(
        inline_options,
    ))));
    CssResult::Ok
}

/// @brief Inline CSS from @p input & write the result to @p output with @p inliner.
/// @param inliner inliner created by css_inliner_new.
/// @param input html to inline.
/// @param output buffer to save the inlined CSS.
/// @param output_size size of @p output in bytes.
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_inline_to(
    inliner: *const CssInliner,
    input: *const c_char,
    output: *mut c_char,
    output_size: size_t,
) -> CssResult {
    let Some(inliner) = (unsafe { inliner.as_ref() }) else {
        return CssResult::NullOptions;
    };
    let html = to_str!(input);
    let mut buffer = CBuffer::new(output, output_size);
    if let Err(e) = inliner.0.inline_to(html, &mut buffer) {
        return e.into();
    };
    buffer.terminate()
}

/// @brief Inline CSS @p fragment into @p input & write the result to @p output with @p inliner.
/// @param inliner inliner created by css_inliner_new.
/// @param input html to inline.
/// @param css css to inline.
/// @param output buffer to save the inlined CSS.
/// @param output_size size of @p output in bytes.
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_inline_fragment_to(
    inliner: *const CssInliner,
    input: *const c_char,
    css: *const c_char,
    output: *mut c_char,
    output_size: size_t,
) -> CssResult {
    let Some(inliner) = (unsafe { inliner.as_ref() }) else {
        return CssResult::NullOptions;
    };
    let html = to_str!(input);
    let css = to_str!(css);
    let mut buffer = CBuffer::new(output, output_size);
    if let Err(e) = inliner.0.inline_fragment_to(html, css, &mut buffer) {
        return e.into();
    };
    buffer.terminate()
}

/// @brief Release an inliner created by css_inliner_new. NULL is a no-op.
/// @param inliner inliner to release.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_free(inliner: *mut CssInliner) {
    if !inliner.is_null() {
        drop(unsafe { Box::from_raw(inliner) });
    }
}

/// @brief Creates an instance of CssInlinerOptions with the default parameters.
/// @return a CssInlinerOptions struct
#[unsafe(no_mangle)]
pub extern "C" fn css_inliner_default_options() -> CssInlinerOptions {
    CssInlinerOptions {
        inline_style_tags: true,
        keep_style_tags: false,
        keep_link_tags: false,
        keep_at_rules: false,
        minify_css: false,
        base_url: ptr::null(),
        load_remote_stylesheets: true,
        cache: std::ptr::null(),
        extra_css: ptr::null(),
        preallocate_node_capacity: 32,
        remove_inlined_selectors: false,
        apply_width_attributes: false,
        apply_height_attributes: false,
        resolve_css_variables: false,
        media_type: ptr::null(),
        keep_classes: true,
        remove_unused_at_rules: false,
        keep_ids: true,
        rewrite_urls_against: ptr::null(),
        offline: false,
    }
}

struct CBuffer {
    buffer: *mut c_char,
    size: size_t,
    pos: usize,
}

impl TryFrom<&CssInlinerOptions> for InlineOptions<'_> {
    type Error = InlineOptionsError;

    fn try_from(value: &CssInlinerOptions) -> Result<Self, Self::Error> {
        let base_url: Option<&str> = unsafe {
            // .as_ref() returns None when the pointer is null
            match value.base_url.as_ref() {
                Some(val) => Some(match CStr::from_ptr(val).to_str() {
                    Ok(val) => val,
                    Err(_) => return Err(InlineOptionsError::InvalidUrl),
                }),
                None => None,
            }
        };
        let rewrite_urls_against: Option<&str> = unsafe {
            match value.rewrite_urls_against.as_ref() {
                Some(val) => Some(match CStr::from_ptr(val).to_str() {
                    Ok(val) => val,
                    Err(_) => return Err(InlineOptionsError::InvalidUrl),
                }),
                None => None,
            }
        };
        let extra_css: Option<&str> = unsafe {
            // .as_ref() returns None when the pointer is null
            match value.extra_css.as_ref() {
                Some(val) => Some(match CStr::from_ptr(val).to_str() {
                    Ok(val) => val,
                    Err(_) => return Err(InlineOptionsError::InvalidExtraCss),
                }),
                None => None,
            }
        };
        let media_type = unsafe {
            match value.media_type.as_ref() {
                Some(val) => Some(match CStr::from_ptr(val).to_str() {
                    Ok(val) => val.to_owned(),
                    Err(_) => return Err(InlineOptionsError::InvalidMediaType),
                }),
                None => None,
            }
        };
        let base_url = match base_url {
            Some(url) => Some(Url::parse(url).map_err(|_| InlineOptionsError::InvalidUrl)?),
            None => None,
        };
        let rewrite_urls_against = match rewrite_urls_against {
            Some(url) => Some(
                Url::parse(url)
                    .ok()
                    .filter(|url| !url.cannot_be_a_base())
                    .ok_or(InlineOptionsError::InvalidUrl)?,
            ),
            None => None,
        };
        let cache = if value.cache.is_null() {
            None
        } else if let Some(size) = NonZeroUsize::new(unsafe { (*value.cache).size }) {
            Some(css_inline::StylesheetCache::new(size))
        } else {
            return Err(InlineOptionsError::InvalidCacheSize);
        };
        let options = InlineOptions::default()
            .inline_style_tags(value.inline_style_tags)
            .keep_style_tags(value.keep_style_tags)
            .keep_link_tags(value.keep_link_tags)
            .keep_at_rules(value.keep_at_rules)
            .minify_css(value.minify_css)
            .base_url(base_url)
            .load_remote_stylesheets(value.load_remote_stylesheets)
            .cache(cache)
            // Copied, so an inliner handle outlives the caller's string
            .extra_css(extra_css.map(|css| Cow::Owned(css.to_owned())))
            .preallocate_node_capacity(value.preallocate_node_capacity)
            .remove_inlined_selectors(value.remove_inlined_selectors)
            .apply_width_attributes(value.apply_width_attributes)
            .apply_height_attributes(value.apply_height_attributes)
            .resolve_css_variables(value.resolve_css_variables)
            .keep_classes(value.keep_classes)
            .remove_unused_at_rules(value.remove_unused_at_rules)
            .keep_ids(value.keep_ids)
            .rewrite_urls_against(rewrite_urls_against)
            .media_type(media_type.map(Cow::Owned))
            .offline(value.offline);
        Ok(options)
    }
}

impl From<InlineOptionsError> for CssResult {
    fn from(value: InlineOptionsError) -> Self {
        match value {
            InlineOptionsError::InvalidUrl => CssResult::InvalidUrl,
            InlineOptionsError::InvalidExtraCss => CssResult::InvalidExtraCss,
            InlineOptionsError::InvalidCacheSize => CssResult::InvalidCacheSize,
            InlineOptionsError::InvalidMediaType => CssResult::InvalidMediaType,
        }
    }
}

impl CBuffer {
    fn new(buffer: *mut c_char, size: size_t) -> Self {
        Self {
            buffer,
            size,
            pos: 0,
        }
    }

    fn terminate(self) -> CssResult {
        if self.pos >= self.size {
            return CssResult::IoError;
        }
        unsafe {
            *self.buffer.add(self.pos) = 0;
        }
        CssResult::Ok
    }
}

impl Write for CBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Because write() attempts to write regardless of buf.len() being higher than self.size,
        // we are going to write all it's possible
        let end = self.size.saturating_sub(1); // size-1 because the buffer needs to be null terminated
        let num_bytes_to_write = cmp::min(end - self.pos, buf.len());
        if num_bytes_to_write != 0 {
            unsafe {
                let dst = self.buffer.add(self.pos);
                ptr::copy_nonoverlapping(buf.as_ptr() as *const c_char, dst, num_bytes_to_write);
            }
            self.pos += num_bytes_to_write;
        }
        Ok(num_bytes_to_write)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        // flush() is not used in this context because we are not using a BufWriter or similar
        // types, so only write() gets a call
        unimplemented!();
    }
}
