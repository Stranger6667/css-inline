use css_inline::{InlineError, InlineOptions, KeepUninlinedCss, TagHandling, TemplateSyntax, Url};
use libc::{c_char, size_t};
use std::{borrow::Cow, cmp, ffi::CStr, io::Write, num::NonZeroUsize, ptr, str::Utf8Error};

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
    /// Stylesheet cache passed to a one-shot function; it is only supported by css_inliner_new.
    CacheRequiresInliner,
    /// Unknown template syntax name, or template delimiters that are NULL or not UTF-8.
    InvalidTemplateSyntax,
    /// Unknown name for what happens to `<style>` or `<link>` tags, or a name that is not UTF-8.
    InvalidTagHandling,
    /// Unknown name for which CSS that was not inlined stays in the output, or a name that is not
    /// UTF-8.
    InvalidKeepUninlinedCss,
    /// A deprecated option conflicts with css_inliner_options_set_style_tags(),
    /// css_inliner_options_set_link_tags() or css_inliner_options_set_keep_uninlined_css(), or
    /// css_inliner_options_set_keep_link_tags() needs css_inliner_options_set_link_tags().
    ConflictingOptions,
}

impl From<InlineError> for CssResult {
    #[allow(deprecated)]
    fn from(value: InlineError) -> Self {
        match value {
            InlineError::Io(_) => CssResult::IoError,
            InlineError::Network { .. } => CssResult::RemoteStylesheetNotAvailable,
            InlineError::MissingStylesheet { .. } => CssResult::MissingStylesheet,
            InlineError::UnsupportedFragmentOption => CssResult::UnsupportedFragmentOption,
            InlineError::ConflictingOptions { .. } => CssResult::ConflictingOptions,
            _ => unreachable!("every `InlineError` variant has a result code"),
        }
    }
}

/// Configuration options for CSS inlining process.
/// Create with css_inliner_options_new, change with the css_inliner_options_set_* functions
/// and release with css_inliner_options_free.
pub struct CssInlinerOptions {
    inline_style_tags: Option<bool>,
    keep_style_tags: Option<bool>,
    keep_link_tags: Option<bool>,
    keep_at_rules: Option<bool>,
    load_remote_stylesheets: Option<bool>,
    cache_size: Option<NonZeroUsize>,
    base_url: Option<Url>,
    extra_css: Option<String>,
    preallocate_node_capacity: usize,
    minify_css: bool,
    remove_inlined_selectors: Option<bool>,
    css_to_attributes: bool,
    apply_width_attributes: bool,
    apply_height_attributes: bool,
    resolve_css_variables: bool,
    media_type: Option<String>,
    keep_classes: bool,
    remove_unused_at_rules: Option<bool>,
    keep_ids: bool,
    keep_important: bool,
    rewrite_urls_against: Option<Url>,
    template_syntax: Vec<TemplateSyntax>,
    style_tags: Option<TagHandling>,
    link_tags: Option<TagHandling>,
    keep_uninlined_css: Option<KeepUninlinedCss>,
}

impl CssInlinerOptions {
    #[allow(deprecated)]
    fn inline_options(&self) -> InlineOptions<'static> {
        let mut options = InlineOptions::default()
            .minify_css(self.minify_css)
            .base_url(self.base_url.clone())
            .cache(self.cache_size.map(css_inline::StylesheetCache::new))
            .extra_css(self.extra_css.clone().map(Cow::Owned))
            .preallocate_node_capacity(self.preallocate_node_capacity)
            .css_to_attributes(self.css_to_attributes)
            .apply_width_attributes(self.apply_width_attributes)
            .apply_height_attributes(self.apply_height_attributes)
            .resolve_css_variables(self.resolve_css_variables)
            .keep_classes(self.keep_classes)
            .keep_ids(self.keep_ids)
            .keep_important(self.keep_important)
            .rewrite_urls_against(self.rewrite_urls_against.clone())
            .media_type(self.media_type.clone().map(Cow::Owned))
            .template_syntax(self.template_syntax.iter().cloned());
        if let Some(enabled) = self.inline_style_tags {
            options = options.inline_style_tags(enabled);
        }
        if let Some(enabled) = self.keep_style_tags {
            options = options.keep_style_tags(enabled);
        }
        if let Some(enabled) = self.keep_link_tags {
            options = options.keep_link_tags(enabled);
        }
        if let Some(enabled) = self.keep_at_rules {
            options = options.keep_at_rules(enabled);
        }
        if let Some(enabled) = self.load_remote_stylesheets {
            options = options.load_remote_stylesheets(enabled);
        }
        if let Some(enabled) = self.remove_inlined_selectors {
            options = options.remove_inlined_selectors(enabled);
        }
        if let Some(enabled) = self.remove_unused_at_rules {
            options = options.remove_unused_at_rules(enabled);
        }
        if let Some(handling) = self.style_tags {
            options = options.style_tags(handling);
        }
        if let Some(handling) = self.link_tags {
            options = options.link_tags(handling);
        }
        if let Some(kept) = self.keep_uninlined_css {
            options = options.keep_uninlined_css(kept);
        }
        options
    }
}

/// @brief Create options with the default values.
/// @return options to release with css_inliner_options_free.
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn css_inliner_options_new() -> *mut CssInlinerOptions {
    Box::into_raw(Box::new(CssInlinerOptions {
        inline_style_tags: None,
        keep_style_tags: None,
        keep_link_tags: None,
        keep_at_rules: None,
        load_remote_stylesheets: None,
        cache_size: None,
        base_url: None,
        extra_css: None,
        preallocate_node_capacity: 32,
        minify_css: false,
        remove_inlined_selectors: None,
        css_to_attributes: false,
        apply_width_attributes: false,
        apply_height_attributes: false,
        resolve_css_variables: false,
        media_type: None,
        keep_classes: true,
        remove_unused_at_rules: None,
        keep_ids: true,
        keep_important: true,
        rewrite_urls_against: None,
        template_syntax: Vec::new(),
        style_tags: None,
        link_tags: None,
        keep_uninlined_css: None,
    }))
}

/// @brief Release options created by css_inliner_options_new. NULL is a no-op.
/// @param options options to release.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_free(options: *mut CssInlinerOptions) {
    if !options.is_null() {
        drop(unsafe { Box::from_raw(options) });
    }
}

macro_rules! set_option {
    ($options:expr, $field:ident, $value:expr) => {{
        let Some(options) = (unsafe { $options.as_mut() }) else {
            return CssResult::NullOptions;
        };
        options.$field = $value;
        CssResult::Ok
    }};
}

/// Copy of a NUL-terminated UTF-8 string; NULL gives `None`.
unsafe fn optional_string(value: *const c_char) -> Result<Option<String>, Utf8Error> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(unsafe { CStr::from_ptr(value) }.to_str()?.to_owned()))
}

unsafe fn optional_url(value: *const c_char) -> Result<Option<Url>, CssResult> {
    match unsafe { optional_string(value) } {
        Ok(Some(url)) => Url::parse(&url)
            .map(Some)
            .map_err(|_| CssResult::InvalidUrl),
        Ok(None) => Ok(None),
        Err(_) => Err(CssResult::InvalidUrl),
    }
}

/// @brief Whether to inline CSS from "style" tags.
/// @deprecated Use css_inliner_options_set_style_tags(): `"inline"` for true, `"remove"` or `"keep"` for false; set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_inline_style_tags(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, inline_style_tags, Some(value))
}

/// @brief Keep "style" tags after inlining.
/// @deprecated Use css_inliner_options_set_style_tags() with `"keep"` without inlining, or css_inliner_options_set_keep_uninlined_css() with `"all"` with it (`"used"` with css_inliner_options_set_remove_unused_at_rules()); set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_style_tags(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_style_tags, Some(value))
}

/// @brief Keep "link" tags after inlining.
/// @deprecated Use css_inliner_options_set_link_tags(): `"keep"` keeps the tag without loading the stylesheet, `"inline"` loads it and removes the tag; set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_link_tags(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_link_tags, Some(value))
}

/// @brief Keep "at-rules" after inlining.
/// @deprecated Use css_inliner_options_set_keep_uninlined_css() with `"at_rules"` (`"used_at_rules"` with css_inliner_options_set_remove_unused_at_rules()); set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_at_rules(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_at_rules, Some(value))
}

/// @brief Whether remote stylesheets should be loaded or not.
/// @deprecated Use css_inliner_options_set_link_tags(): `"inline"` for true, `"remove"` or `"keep"` for false; set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_load_remote_stylesheets(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, load_remote_stylesheets, Some(value))
}

/// @brief Cache up to @p size external stylesheets. Only supported by css_inliner_new.
/// @return CSS_RESULT_INVALID_CACHE_SIZE if @p size is 0, CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_cache(
    options: *mut CssInlinerOptions,
    size: size_t,
) -> CssResult {
    let Some(size) = NonZeroUsize::new(size) else {
        return CssResult::InvalidCacheSize;
    };
    set_option!(options, cache_size, Some(size))
}

/// @brief Used for loading external stylesheets via relative URLs. NULL clears it.
/// @return CSS_RESULT_INVALID_URL if @p value is not a valid URL, CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_base_url(
    options: *mut CssInlinerOptions,
    value: *const c_char,
) -> CssResult {
    let base_url = match unsafe { optional_url(value) } {
        Ok(base_url) => base_url,
        Err(error) => return error,
    };
    set_option!(options, base_url, base_url)
}

/// @brief Additional CSS to inline. NULL clears it.
/// @return CSS_RESULT_INVALID_EXTRA_CSS if @p value is not UTF-8, CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_extra_css(
    options: *mut CssInlinerOptions,
    value: *const c_char,
) -> CssResult {
    let Ok(extra_css) = (unsafe { optional_string(value) }) else {
        return CssResult::InvalidExtraCss;
    };
    set_option!(options, extra_css, extra_css)
}

/// @brief Pre-allocate capacity for HTML nodes during parsing.
/// It can improve performance when you have an estimate of the number of nodes in your HTML document.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_preallocate_node_capacity(
    options: *mut CssInlinerOptions,
    value: size_t,
) -> CssResult {
    set_option!(options, preallocate_node_capacity, value)
}

/// @brief Remove trailing semicolons and spaces between properties and values.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_minify_css(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, minify_css, value)
}

/// @brief Remove selectors that were successfully inlined from inline `<style>` blocks.
/// @deprecated Use css_inliner_options_set_keep_uninlined_css() with `"all"` (`"used"` with css_inliner_options_set_remove_unused_at_rules()); set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_remove_inlined_selectors(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, remove_inlined_selectors, Some(value))
}

/// @brief Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email
/// clients that ignore it.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_css_to_attributes(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, css_to_attributes, value)
}

/// @brief Apply `width` HTML attributes from CSS `width` properties on supported elements.
/// @deprecated Use css_inliner_options_set_css_to_attributes().
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_apply_width_attributes(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, apply_width_attributes, value)
}

/// @brief Apply `height` HTML attributes from CSS `height` properties on supported elements.
/// @deprecated Use css_inliner_options_set_css_to_attributes().
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_apply_height_attributes(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, apply_height_attributes, value)
}

/// @brief Substitute `var()` references with the values of the custom properties they refer to
/// and drop the `--*` declarations from the inlined styles.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_resolve_css_variables(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, resolve_css_variables, value)
}

/// @brief Inline rules from `@media` blocks that apply to this media type, e.g. `print`.
/// Queries with media features, such as `(min-width: 600px)`, never apply. NULL clears it.
/// @return CSS_RESULT_INVALID_MEDIA_TYPE if @p value is not UTF-8, CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_media_type(
    options: *mut CssInlinerOptions,
    value: *const c_char,
) -> CssResult {
    let Ok(media_type) = (unsafe { optional_string(value) }) else {
        return CssResult::InvalidMediaType;
    };
    set_option!(options, media_type, media_type)
}

/// @brief Keep `class` attributes in the output.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_classes(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_classes, value)
}

/// @brief Remove rules that match no element from the conditional at-rules (`@media`, `@supports`, ...) kept in the output.
/// @deprecated Use css_inliner_options_set_keep_uninlined_css() with `"used_at_rules"` or `"used"`; set both css_inliner_options_set_link_tags() and css_inliner_options_set_keep_uninlined_css(), their defaults change in 1.0.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_remove_unused_at_rules(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, remove_unused_at_rules, Some(value))
}

/// @brief Keep `id` attributes in the output.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_ids(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_ids, value)
}

/// @brief Keep `!important` in declarations inlined from stylesheets.
/// @return CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_important(
    options: *mut CssInlinerOptions,
    value: bool,
) -> CssResult {
    set_option!(options, keep_important, value)
}

/// @brief Rewrite relative URLs to absolute ones against this base. NULL clears it.
/// @return CSS_RESULT_INVALID_URL if @p value is not a URL that can be a base, CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_rewrite_urls_against(
    options: *mut CssInlinerOptions,
    value: *const c_char,
) -> CssResult {
    let rewrite_urls_against = match unsafe { optional_url(value) } {
        Ok(Some(url)) if url.cannot_be_a_base() => return CssResult::InvalidUrl,
        Ok(url) => url,
        Err(error) => return error,
    };
    set_option!(options, rewrite_urls_against, rewrite_urls_against)
}

/// Parse a tag handling name, or NULL for the default, into the field `$field` of `$options`.
macro_rules! set_tag_handling {
    ($options:expr, $field:ident, $name:expr) => {{
        let handling = match unsafe { optional_string($name) } {
            Ok(Some(name)) => match name.parse() {
                Ok(handling) => Some(handling),
                Err(_) => return CssResult::InvalidTagHandling,
            },
            Ok(None) => None,
            Err(_) => return CssResult::InvalidTagHandling,
        };
        set_option!($options, $field, handling)
    }};
}

/// @brief What happens to "style" tags and their CSS: `keep`, `remove` or `inline` (default).
/// NULL restores the default.
/// @return CSS_RESULT_INVALID_TAG_HANDLING if @p name is not one of these names,
/// CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_style_tags(
    options: *mut CssInlinerOptions,
    name: *const c_char,
) -> CssResult {
    set_tag_handling!(options, style_tags, name)
}

/// @brief What happens to "link" tags and their CSS, with the same names as
/// css_inliner_options_set_style_tags(). Use `keep` or `remove` for untrusted HTML: `inline`
/// loads stylesheets over the network or from local files.
/// NULL restores the default.
/// @return CSS_RESULT_INVALID_TAG_HANDLING if @p name is not one of these names,
/// CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_link_tags(
    options: *mut CssInlinerOptions,
    name: *const c_char,
) -> CssResult {
    set_tag_handling!(options, link_tags, name)
}

/// @brief Which CSS that was not inlined stays in the output: `none` (default), `at_rules`,
/// `used_at_rules`, `all` or `used`. Inlined "style" tags keep it in place; inlined "link" tags
/// and extra CSS keep it in a new "style" tag at the end of "head".
/// NULL restores the default.
/// @return CSS_RESULT_INVALID_KEEP_UNINLINED_CSS if @p name is not one of these names,
/// CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_set_keep_uninlined_css(
    options: *mut CssInlinerOptions,
    name: *const c_char,
) -> CssResult {
    let kept = match unsafe { optional_string(name) } {
        Ok(Some(name)) => match name.parse() {
            Ok(kept) => Some(kept),
            Err(_) => return CssResult::InvalidKeepUninlinedCss,
        },
        Ok(None) => None,
        Err(_) => return CssResult::InvalidKeepUninlinedCss,
    };
    set_option!(options, keep_uninlined_css, kept)
}

/// @brief Keep template code in this syntax as written, for HTML that a template engine renders
/// after inlining: `handlebars`, `jinja`, `erb`, `php`, `blade` or `freemarker`. Call it once per syntax.
/// @return CSS_RESULT_INVALID_TEMPLATE_SYNTAX if @p name is NULL or not one of these names,
/// CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_add_template_syntax(
    options: *mut CssInlinerOptions,
    name: *const c_char,
) -> CssResult {
    let Ok(Some(name)) = (unsafe { optional_string(name) }) else {
        return CssResult::InvalidTemplateSyntax;
    };
    let Ok(syntax) = name.parse() else {
        return CssResult::InvalidTemplateSyntax;
    };
    let Some(options) = (unsafe { options.as_mut() }) else {
        return CssResult::NullOptions;
    };
    options.template_syntax.push(syntax);
    CssResult::Ok
}

/// @brief Keep template code from @p start to the nearest @p end as written, e.g. `{` and `}` for
/// Smarty. Call it once per pair.
/// @return CSS_RESULT_INVALID_TEMPLATE_SYNTAX if @p start or @p end is NULL or not UTF-8,
/// CSS_RESULT_NULL_OPTIONS if @p options is NULL.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inliner_options_add_template_delimiters(
    options: *mut CssInlinerOptions,
    start: *const c_char,
    end: *const c_char,
) -> CssResult {
    let (Ok(Some(start)), Ok(Some(end))) = (unsafe { optional_string(start) }, unsafe {
        optional_string(end)
    }) else {
        return CssResult::InvalidTemplateSyntax;
    };
    let Some(options) = (unsafe { options.as_mut() }) else {
        return CssResult::NullOptions;
    };
    options
        .template_syntax
        .push(TemplateSyntax::custom(start, end));
    CssResult::Ok
}

macro_rules! one_shot_inliner {
    ($options:expr) => {
        match unsafe { $options.as_ref() } {
            Some(options) if options.cache_size.is_some() => {
                return CssResult::CacheRequiresInliner;
            }
            Some(options) => css_inline::CssInliner::new(options.inline_options()),
            None => return CssResult::NullOptions,
        }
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
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred.
/// CSS_RESULT_CACHE_REQUIRES_INLINER if @p options has a stylesheet cache.
#[allow(clippy::missing_safety_doc)]
#[must_use]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn css_inline_to(
    options: *const CssInlinerOptions,
    input: *const c_char,
    output: *mut c_char,
    output_size: size_t,
) -> CssResult {
    let inliner = one_shot_inliner!(options);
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
/// @return a CSS_RESULT enum variant regarding if the operation was a success or an error occurred.
/// CSS_RESULT_CACHE_REQUIRES_INLINER if @p options has a stylesheet cache.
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
    let inliner = one_shot_inliner!(options);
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
    *out = Box::into_raw(Box::new(CssInliner(css_inline::CssInliner::new(
        options.inline_options(),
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

struct CBuffer {
    buffer: *mut c_char,
    size: size_t,
    pos: usize,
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
