//! Ruby bindings for css-inline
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
    unreachable_pub,
    unused_extern_crates,
    unused_import_braces,
    unused_qualifications,
    variant_size_differences,
    rust_2018_idioms,
    rust_2018_compatibility,
    rust_2021_compatibility
)]
use css_inline as rust_inline;
use magnus::{
    DataTypeFunctions, ExceptionClass, KwArgs, RHash, Ruby, Symbol, TryConvert, TypedData, Value,
    function, method,
    prelude::*,
    r_hash::ForEach,
    scan_args::{Args, get_kwargs, scan_args},
    typed_data::Obj,
    value::{Lazy, Qfalse, Qtrue},
};
use rayon::prelude::*;
use std::{
    borrow::Cow,
    cell::Cell,
    ffi::c_void,
    fmt::Write,
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    ptr::null_mut,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

type RubyResult<T> = Result<T, magnus::Error>;

#[allow(clippy::struct_excessive_bools)]
struct Options {
    /// Whether to inline CSS from "style" tags.
    ///
    /// Sometimes HTML may include a lot of boilerplate styles, that are not applicable in every
    /// scenario, and it is useful to ignore them and use `extra_css` instead.
    inline_style_tags: Option<bool>,
    /// Keep "style" tags after inlining.
    keep_style_tags: Option<bool>,
    /// Keep "link" tags after inlining.
    keep_link_tags: Option<bool>,
    /// Keep "at-rules" after inlining.
    keep_at_rules: Option<bool>,
    /// Remove trailing semicolons and spaces between properties and values.
    minify_css: Option<bool>,
    /// Used for loading external stylesheets via relative URLs.
    base_url: Option<String>,
    /// Whether remote stylesheets should be loaded or not.
    load_remote_stylesheets: Option<bool>,
    /// An LRU Cache for external stylesheets.
    cache: Option<Obj<StylesheetCache>>,
    /// Additional CSS to inline.
    extra_css: Option<String>,
    /// Pre-allocate capacity for HTML nodes during parsing.
    /// It can improve performance when you have an estimate of the number of nodes in your HTML document.
    preallocate_node_capacity: Option<usize>,
    /// Remove selectors that were successfully inlined from inline `<style>` blocks.
    remove_inlined_selectors: Option<bool>,
    /// Add HTML attributes that repeat inlined CSS for email clients that ignore it.
    css_to_attributes: Option<bool>,
    /// Apply `width` HTML attributes from CSS `width` properties on supported elements.
    apply_width_attributes: Option<bool>,
    /// Apply `height` HTML attributes from CSS `height` properties on supported elements.
    apply_height_attributes: Option<bool>,
    /// Substitute `var()` references with the values of the custom properties they refer to
    /// and drop the `--*` declarations from the inlined styles.
    resolve_css_variables: Option<bool>,
    /// Inline rules from `@media` blocks that apply to this media type.
    media_type: Option<String>,
    /// Keep `class` attributes in the output.
    keep_classes: Option<bool>,
    /// Remove rules that match no element from the conditional at-rules (`@media`, `@supports`, ...) kept in the output.
    remove_unused_at_rules: Option<bool>,
    /// Keep `id` attributes in the output.
    keep_ids: Option<bool>,
    /// Keep `!important` in declarations inlined from stylesheets.
    keep_important: Option<bool>,
    /// Rewrite relative URLs to absolute ones against this base.
    rewrite_urls_against: Option<String>,
    /// Template syntaxes whose code is kept as written.
    template_syntax: Vec<rust_inline::TemplateSyntax>,
    /// What happens to `<style>` tags and their CSS.
    style_tags: Option<rust_inline::TagHandling>,
    /// What happens to `<link>` tags and their CSS.
    link_tags: Option<rust_inline::TagHandling>,
    /// Which CSS that was not inlined stays in the output.
    keep_uninlined_css: Option<rust_inline::KeepUninlinedCss>,
}

/// Names of the `Options` fields.
const OPTION_NAMES: &[&str] = &[
    "inline_style_tags",
    "keep_style_tags",
    "keep_link_tags",
    "keep_at_rules",
    "minify_css",
    "base_url",
    "load_remote_stylesheets",
    "cache",
    "extra_css",
    "preallocate_node_capacity",
    "remove_inlined_selectors",
    "css_to_attributes",
    "apply_width_attributes",
    "apply_height_attributes",
    "resolve_css_variables",
    "media_type",
    "keep_classes",
    "remove_unused_at_rules",
    "keep_ids",
    "keep_important",
    "rewrite_urls_against",
    "template_syntax",
    "template_delimiters",
    "style_tags",
    "link_tags",
    "keep_uninlined_css",
];

fn check_option_names(ruby: &Ruby, hash: RHash, allowed: &[&str]) -> RubyResult<()> {
    hash.foreach(|name: Symbol, _: Value| {
        let name = name.name()?;
        if allowed.contains(&name.as_ref()) {
            Ok(ForEach::Continue)
        } else {
            Err(magnus::Error::new(
                ruby.exception_arg_error(),
                format!("unknown option `{name}`"),
            ))
        }
    })
}

/// Read a boolean option, rejecting values other than `true`, `false` and `nil`.
fn bool_option(ruby: &Ruby, hash: RHash, name: &str) -> RubyResult<Option<bool>> {
    let value: Value = hash.aref(ruby.to_symbol(name))?;
    if value.is_nil() {
        Ok(None)
    } else if Qtrue::from_value(value).is_some() {
        Ok(Some(true))
    } else if Qfalse::from_value(value).is_some() {
        Ok(Some(false))
    } else {
        Err(magnus::Error::new(
            ruby.exception_type_error(),
            format!("`{name}` must be true, false or nil"),
        ))
    }
}

/// Template syntaxes from preset names and start and end delimiter pairs.
fn template_syntax(ruby: &Ruby, hash: RHash) -> RubyResult<Vec<rust_inline::TemplateSyntax>> {
    let mut syntax = Vec::new();
    let names = hash.aref::<_, Option<Vec<String>>>(ruby.to_symbol("template_syntax"))?;
    for name in names.unwrap_or_default() {
        syntax.push(
            name.parse()
                .map_err(|error: rust_inline::ParseTemplateSyntaxError| {
                    magnus::Error::new(ruby.exception_arg_error(), error.to_string())
                })?,
        );
    }
    let delimiters =
        hash.aref::<_, Option<Vec<(String, String)>>>(ruby.to_symbol("template_delimiters"))?;
    for (start, end) in delimiters.unwrap_or_default() {
        syntax.push(rust_inline::TemplateSyntax::custom(start, end));
    }
    Ok(syntax)
}

/// What happens to `<style>` or `<link>` tags, from its name.
fn tag_handling(
    ruby: &Ruby,
    hash: RHash,
    name: &str,
) -> RubyResult<Option<rust_inline::TagHandling>> {
    hash.aref::<_, Option<String>>(ruby.to_symbol(name))?
        .map(|value| {
            value
                .parse()
                .map_err(|error: rust_inline::ParseTagHandlingError| {
                    magnus::Error::new(ruby.exception_arg_error(), error.to_string())
                })
        })
        .transpose()
}

/// Which CSS that was not inlined stays in the output, from its name.
fn keep_uninlined_css(
    ruby: &Ruby,
    hash: RHash,
) -> RubyResult<Option<rust_inline::KeepUninlinedCss>> {
    hash.aref::<_, Option<String>>(ruby.to_symbol("keep_uninlined_css"))?
        .map(|value| {
            value
                .parse()
                .map_err(|error: rust_inline::ParseKeepUninlinedCssError| {
                    magnus::Error::new(ruby.exception_arg_error(), error.to_string())
                })
        })
        .transpose()
}

impl TryConvert for Options {
    fn try_convert(v: Value) -> Result<Self, magnus::Error> {
        let h = RHash::try_convert(v)?;
        let ruby = Ruby::get_with(v);
        check_option_names(&ruby, h, OPTION_NAMES)?;
        Ok(Self {
            inline_style_tags: bool_option(&ruby, h, "inline_style_tags")?,
            keep_style_tags: bool_option(&ruby, h, "keep_style_tags")?,
            keep_link_tags: bool_option(&ruby, h, "keep_link_tags")?,
            keep_at_rules: bool_option(&ruby, h, "keep_at_rules")?,
            minify_css: bool_option(&ruby, h, "minify_css")?,
            base_url: h.aref::<_, Option<String>>(ruby.to_symbol("base_url"))?,
            load_remote_stylesheets: bool_option(&ruby, h, "load_remote_stylesheets")?,
            cache: h.aref::<_, Option<Obj<StylesheetCache>>>(ruby.to_symbol("cache"))?,
            extra_css: h.aref::<_, Option<String>>(ruby.to_symbol("extra_css"))?,
            preallocate_node_capacity: h
                .aref::<_, Option<usize>>(ruby.to_symbol("preallocate_node_capacity"))?,
            remove_inlined_selectors: bool_option(&ruby, h, "remove_inlined_selectors")?,
            css_to_attributes: bool_option(&ruby, h, "css_to_attributes")?,
            apply_width_attributes: bool_option(&ruby, h, "apply_width_attributes")?,
            apply_height_attributes: bool_option(&ruby, h, "apply_height_attributes")?,
            resolve_css_variables: bool_option(&ruby, h, "resolve_css_variables")?,
            media_type: h.aref::<_, Option<String>>(ruby.to_symbol("media_type"))?,
            keep_classes: bool_option(&ruby, h, "keep_classes")?,
            remove_unused_at_rules: bool_option(&ruby, h, "remove_unused_at_rules")?,
            keep_ids: bool_option(&ruby, h, "keep_ids")?,
            keep_important: bool_option(&ruby, h, "keep_important")?,
            rewrite_urls_against: h
                .aref::<_, Option<String>>(ruby.to_symbol("rewrite_urls_against"))?,
            template_syntax: template_syntax(&ruby, h)?,
            style_tags: tag_handling(&ruby, h, "style_tags")?,
            link_tags: tag_handling(&ruby, h, "link_tags")?,
            keep_uninlined_css: keep_uninlined_css(&ruby, h)?,
        })
    }
}

/// Emit a warning through `Kernel#warn`, pointing at the caller.
fn warn_deprecated(ruby: &Ruby, message: &str) -> RubyResult<()> {
    let options = ruby.hash_new();
    options.aset(ruby.to_symbol("uplevel"), 0)?;
    ruby.module_kernel()
        .funcall::<_, _, Value>("warn", (message, KwArgs(options)))?;
    Ok(())
}

fn parse_options<Req>(
    args: &Args<Req, (), (), (), RHash, ()>,
) -> RubyResult<rust_inline::InlineOptions<'static>> {
    let kwargs: Options = Options::try_convert(args.keywords.as_value())?;
    let ruby = Ruby::get_with(args.keywords);
    for (used, message) in [
        (
            kwargs.apply_width_attributes.is_some(),
            "`apply_width_attributes` is deprecated, use `css_to_attributes`",
        ),
        (
            kwargs.apply_height_attributes.is_some(),
            "`apply_height_attributes` is deprecated, use `css_to_attributes`",
        ),
    ] {
        if used {
            warn_deprecated(&ruby, message)?;
        }
    }
    #[allow(deprecated)]
    let mut options = rust_inline::InlineOptions::default()
        .minify_css(kwargs.minify_css.unwrap_or(false))
        .base_url(parse_url(kwargs.base_url)?)
        .cache(
            kwargs
                .cache
                .map(|cache| rust_inline::StylesheetCache::new(cache.size.get())),
        )
        .extra_css(kwargs.extra_css.map(Cow::Owned))
        .preallocate_node_capacity(kwargs.preallocate_node_capacity.unwrap_or(32))
        .css_to_attributes(kwargs.css_to_attributes.unwrap_or(false))
        .apply_width_attributes(kwargs.apply_width_attributes.unwrap_or(false))
        .apply_height_attributes(kwargs.apply_height_attributes.unwrap_or(false))
        .resolve_css_variables(kwargs.resolve_css_variables.unwrap_or(false))
        .keep_classes(kwargs.keep_classes.unwrap_or(true))
        .keep_ids(kwargs.keep_ids.unwrap_or(true))
        .keep_important(kwargs.keep_important.unwrap_or(true))
        .rewrite_urls_against(parse_base_url(kwargs.rewrite_urls_against)?)
        .media_type(kwargs.media_type.map(Cow::Owned))
        .template_syntax(kwargs.template_syntax);
    #[allow(deprecated)]
    {
        if let Some(enabled) = kwargs.inline_style_tags {
            options = options.inline_style_tags(enabled);
        }
        if let Some(enabled) = kwargs.keep_style_tags {
            options = options.keep_style_tags(enabled);
        }
        if let Some(enabled) = kwargs.keep_link_tags {
            options = options.keep_link_tags(enabled);
        }
        if let Some(enabled) = kwargs.keep_at_rules {
            options = options.keep_at_rules(enabled);
        }
        if let Some(enabled) = kwargs.load_remote_stylesheets {
            options = options.load_remote_stylesheets(enabled);
        }
        if let Some(enabled) = kwargs.remove_inlined_selectors {
            options = options.remove_inlined_selectors(enabled);
        }
        if let Some(enabled) = kwargs.remove_unused_at_rules {
            options = options.remove_unused_at_rules(enabled);
        }
    }
    if let Some(handling) = kwargs.style_tags {
        options = options.style_tags(handling);
    }
    if let Some(handling) = kwargs.link_tags {
        options = options.link_tags(handling);
    }
    if let Some(kept) = kwargs.keep_uninlined_css {
        options = options.keep_uninlined_css(kept);
    }
    let replacement = options.replacement();
    let replaced = [
        kwargs.inline_style_tags,
        kwargs.keep_style_tags,
        kwargs.remove_inlined_selectors,
        kwargs.keep_at_rules,
        kwargs.load_remote_stylesheets,
        kwargs.keep_link_tags,
        kwargs.remove_unused_at_rules,
    ];
    for (index, (option, value)) in REPLACED_OPTIONS.iter().zip(replaced).enumerate() {
        let bit = 1 << index;
        if value.is_some() && WARNED_REPLACED_OPTIONS.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
            warn_deprecated(&ruby, &replaced_option_message(option, replacement))?;
        }
    }
    Ok(options)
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
    let style_tags = format!("style_tags: \"{}\"", replacement.style_tags);
    let kept = format!("keep_uninlined_css: \"{}\"", replacement.keep_uninlined_css);
    let mut message =
        format!("`{option}` is deprecated; in place of the deprecated options, pass `");
    if let Some(link_tags) = replacement.link_tags {
        write!(message, "{style_tags}, link_tags: \"{link_tags}\", {kept}`")
            .expect("Failed to write to buffer");
    } else {
        write!(message, "{style_tags}, {kept}` with `link_tags: \"inline\"` (stylesheet loaded, `<link>` removed) or `link_tags: \"keep\"` (`<link>` kept, not loaded)")
            .expect("Failed to write to buffer");
    }
    if replacement.style_at_rules_without_inlining {
        message.push_str(
            "; `<style>` at-rules are no longer kept: `style_tags: \"inline\"` keeps them and inlines the other rules",
        );
    }
    message
}

/// Warn, once per process, when a default that changes in 1.0 changed the output of a call.
fn warn_default_changes(inliner: &rust_inline::CssInliner<'_>) -> RubyResult<()> {
    let changes = inliner.default_changes();
    let mut call = Vec::new();
    if let Some(kept) = changes.keep_uninlined_css {
        call.push(format!("keep_uninlined_css: \"{kept}\""));
    }
    if let Some(link_tags) = changes.link_tags {
        call.push(format!("link_tags: \"{link_tags}\""));
    }
    if call.is_empty() || WARNED_DEFAULT_CHANGES.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    let ruby = Ruby::get().expect("Always called from a Ruby thread");
    warn_deprecated(
        &ruby,
        &format!(
            "This output depends on defaults that change in css-inline 1.0; to keep it, pass `{}`",
            call.join(", ")
        ),
    )
}

/// Options of the module functions, which build a fresh inliner per call, so a cache would never be reused.
fn parse_module_options<Req>(
    args: &Args<Req, (), (), (), RHash, ()>,
) -> RubyResult<rust_inline::InlineOptions<'static>> {
    let ruby = Ruby::get_with(args.keywords);
    if args.keywords.get(ruby.to_symbol("cache")).is_some() {
        return Err(magnus::Error::new(
            ruby.exception_arg_error(),
            "`cache` is only supported by `CSSInliner`",
        ));
    }
    parse_options(args)
}

#[derive(DataTypeFunctions, TypedData)]
#[magnus(class = "CSSInline::StylesheetCache")]
struct StylesheetCache {
    size: Cell<NonZeroUsize>,
}

impl Default for StylesheetCache {
    fn default() -> Self {
        StylesheetCache {
            size: Cell::new(DEFAULT_CACHE_SIZE),
        }
    }
}

const DEFAULT_CACHE_SIZE: NonZeroUsize = NonZeroUsize::new(8).expect("8 is not zero");

fn copy_error(class: &str) -> magnus::Error {
    let ruby = Ruby::get().expect("Always called from a Ruby thread");
    magnus::Error::new(ruby.exception_type_error(), format!("can't copy {class}"))
}

impl StylesheetCache {
    fn initialize(&self, args: &[Value]) -> RubyResult<()> {
        fn error() -> magnus::Error {
            let ruby = Ruby::get().expect("Always called from a Ruby thread");
            magnus::Error::new(
                ruby.exception_arg_error(),
                "Cache size must be an integer greater than zero",
            )
        }

        let args: Args<(), (), (), (), RHash, ()> = scan_args::<(), _, _, _, RHash, _>(args)?;
        let ruby = Ruby::get_with(args.keywords);
        check_option_names(&ruby, args.keywords, &["size"])?;
        let kwargs = get_kwargs::<_, (), (Option<usize>,), ()>(args.keywords, &[], &["size"])
            .map_err(|_| error())?;
        let size = match kwargs.optional.0 {
            Some(size) => NonZeroUsize::new(size).ok_or_else(error)?,
            None => DEFAULT_CACHE_SIZE,
        };
        self.size.set(size);
        Ok(())
    }

    fn initialize_copy(_receiver: Value, _source: Value) -> RubyResult<()> {
        Err(copy_error("CSSInline::StylesheetCache"))
    }
}

#[derive(Default)]
#[magnus::wrap(class = "CSSInline::CSSInliner")]
struct CSSInliner {
    inner: OnceLock<rust_inline::CssInliner<'static>>,
}

fn define_error(ruby: &Ruby, name: &str, superclass: ExceptionClass) -> ExceptionClass {
    ruby.define_module("CSSInline")
        .and_then(|module| module.define_error(name, superclass))
        .expect("Defining an error class under `CSSInline` does not fail")
}

static INLINE_ERROR: Lazy<ExceptionClass> =
    Lazy::new(|ruby| define_error(ruby, "InlineError", ruby.exception_standard_error()));
static MISSING_STYLESHEET_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| {
    define_error(
        ruby,
        "MissingStylesheetError",
        ruby.get_inner(&INLINE_ERROR),
    )
});
static IO_ERROR: Lazy<ExceptionClass> =
    Lazy::new(|ruby| define_error(ruby, "IoError", ruby.get_inner(&INLINE_ERROR)));
static NETWORK_ERROR: Lazy<ExceptionClass> =
    Lazy::new(|ruby| define_error(ruby, "NetworkError", ruby.get_inner(&INLINE_ERROR)));
static UNSUPPORTED_FRAGMENT_OPTION_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| {
    define_error(
        ruby,
        "UnsupportedFragmentOptionError",
        ruby.get_inner(&INLINE_ERROR),
    )
});
static INVALID_URL_ERROR: Lazy<ExceptionClass> =
    Lazy::new(|ruby| define_error(ruby, "InvalidUrlError", ruby.get_inner(&INLINE_ERROR)));

struct InlineErrorWrapper(rust_inline::InlineError);

impl From<InlineErrorWrapper> for magnus::Error {
    #[allow(deprecated)]
    fn from(error: InlineErrorWrapper) -> Self {
        let ruby = Ruby::get().expect("Always called from a Ruby thread");
        if let rust_inline::InlineError::ConflictingOptions { .. } = error.0 {
            return magnus::Error::new(ruby.exception_arg_error(), error.0.to_string());
        }
        let class = match error.0 {
            rust_inline::InlineError::MissingStylesheet { .. } => &MISSING_STYLESHEET_ERROR,
            rust_inline::InlineError::Io(_) => &IO_ERROR,
            rust_inline::InlineError::Network { .. } => &NETWORK_ERROR,
            rust_inline::InlineError::UnsupportedFragmentOption => {
                &UNSUPPORTED_FRAGMENT_OPTION_ERROR
            }
            _ => unreachable!("every `InlineError` variant has an exception class"),
        };
        magnus::Error::new(ruby.get_inner(class), error.0.to_string())
    }
}

struct UrlError {
    error: url::ParseError,
    url: String,
}

impl From<UrlError> for magnus::Error {
    fn from(error: UrlError) -> magnus::Error {
        let ruby = Ruby::get().expect("Always called from a Ruby thread");
        magnus::Error::new(
            ruby.get_inner(&INVALID_URL_ERROR),
            format!("{}: {}", error.error, error.url),
        )
    }
}

fn parse_url(url: Option<String>) -> RubyResult<Option<rust_inline::Url>> {
    Ok(if let Some(url) = url {
        Some(rust_inline::Url::parse(url.as_str()).map_err(|error| UrlError { error, url })?)
    } else {
        None
    })
}

/// Parse a URL that relative URLs are resolved against.
fn parse_base_url(url: Option<String>) -> RubyResult<Option<rust_inline::Url>> {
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

/// Run `func` with the GVL released, so other Ruby threads keep running while it inlines or loads stylesheets.
/// `func` must not touch Ruby objects; convert its errors after it returns.
#[allow(unsafe_code)]
fn without_gvl<T, F: FnOnce() -> T>(func: F) -> T {
    struct Call<T, F> {
        func: Option<F>,
        result: Option<std::thread::Result<T>>,
    }

    unsafe extern "C" fn call<T, F: FnOnce() -> T>(data: *mut c_void) -> *mut c_void {
        // SAFETY: `data` is the `Call` below, alive until `rb_thread_call_without_gvl` returns
        let call = unsafe { &mut *data.cast::<Call<T, F>>() };
        let func = call.func.take().expect("Called once");
        call.result = Some(catch_unwind(AssertUnwindSafe(func)));
        null_mut()
    }

    let mut data = Call {
        func: Some(func),
        result: None,
    };
    // SAFETY: `call` touches no Ruby objects, so it may run without the GVL
    unsafe {
        rb_sys::rb_thread_call_without_gvl(
            Some(call::<T, F>),
            (&raw mut data).cast(),
            None,
            null_mut(),
        );
    }
    match data.result.expect("Inlining runs to completion") {
        Ok(result) => result,
        Err(panic) => resume_unwind(panic),
    }
}

impl CSSInliner {
    fn initialize(&self, args: &[Value]) -> RubyResult<()> {
        let args = scan_args::<(), _, _, _, _, _>(args)?;
        let options = parse_options(&args)?;
        self.inner
            .set(rust_inline::CssInliner::new(options))
            .map_err(|_| {
                let ruby = Ruby::get_with(args.keywords);
                magnus::Error::new(
                    ruby.exception_type_error(),
                    "already initialized CSSInline::CSSInliner",
                )
            })
    }

    fn initialize_copy(_receiver: Value, _source: Value) -> RubyResult<()> {
        Err(copy_error("CSSInline::CSSInliner"))
    }

    fn inner(&self) -> RubyResult<&rust_inline::CssInliner<'static>> {
        self.inner.get().ok_or_else(|| {
            let ruby = Ruby::get().expect("Always called from a Ruby thread");
            magnus::Error::new(
                ruby.exception_type_error(),
                "uninitialized CSSInline::CSSInliner",
            )
        })
    }

    #[allow(clippy::needless_pass_by_value)]
    fn inline(&self, html: String) -> RubyResult<String> {
        let inner = self.inner()?;
        let output = without_gvl(|| inner.inline(&html)).map_err(InlineErrorWrapper)?;
        warn_default_changes(inner)?;
        Ok(output)
    }

    #[allow(clippy::needless_pass_by_value)]
    fn inline_fragment(&self, html: String, css: String) -> RubyResult<String> {
        let inner = self.inner()?;
        let output =
            without_gvl(|| inner.inline_fragment(&html, &css)).map_err(InlineErrorWrapper)?;
        warn_default_changes(inner)?;
        Ok(output)
    }

    #[allow(clippy::needless_pass_by_value)]
    fn inline_many(&self, html: Vec<String>) -> RubyResult<Vec<String>> {
        let inner = self.inner()?;
        let output = without_gvl(|| inline_many_impl(&html, inner)).map_err(InlineErrorWrapper)?;
        warn_default_changes(inner)?;
        Ok(output)
    }

    #[allow(clippy::needless_pass_by_value)]
    fn inline_many_fragments(&self, html: Vec<String>, css: String) -> RubyResult<Vec<String>> {
        let inner = self.inner()?;
        let output = without_gvl(|| inline_many_fragments_impl(&html, &css, inner))
            .map_err(InlineErrorWrapper)?;
        warn_default_changes(inner)?;
        Ok(output)
    }
}

fn inline(args: &[Value]) -> RubyResult<String> {
    let args = scan_args::<(String,), _, _, _, _, _>(args)?;
    let options = parse_module_options(&args)?;
    let html = args.required.0;
    let inliner = rust_inline::CssInliner::new(options);
    let output = without_gvl(|| inliner.inline(&html)).map_err(InlineErrorWrapper)?;
    warn_default_changes(&inliner)?;
    Ok(output)
}

fn inline_fragment(args: &[Value]) -> RubyResult<String> {
    let args = scan_args::<(String, String), _, _, _, _, _>(args)?;
    let options = parse_module_options(&args)?;
    let html = args.required.0;
    let css = args.required.1;
    let inliner = rust_inline::CssInliner::new(options);
    let output =
        without_gvl(|| inliner.inline_fragment(&html, &css)).map_err(InlineErrorWrapper)?;
    warn_default_changes(&inliner)?;
    Ok(output)
}

fn inline_many(args: &[Value]) -> RubyResult<Vec<String>> {
    let args = scan_args::<(Vec<String>,), _, _, _, _, _>(args)?;
    let options = parse_module_options(&args)?;
    let htmls = args.required.0;
    let inliner = rust_inline::CssInliner::new(options);
    let output = without_gvl(|| inline_many_impl(&htmls, &inliner)).map_err(InlineErrorWrapper)?;
    warn_default_changes(&inliner)?;
    Ok(output)
}

fn inline_many_impl(
    htmls: &[String],
    inliner: &rust_inline::CssInliner<'static>,
) -> Result<Vec<String>, rust_inline::InlineError> {
    htmls.par_iter().map(|html| inliner.inline(html)).collect()
}

fn inline_many_fragments(args: &[Value]) -> RubyResult<Vec<String>> {
    let args = scan_args::<(Vec<String>, String), _, _, _, _, _>(args)?;
    let options = parse_module_options(&args)?;
    let (htmls, css) = args.required;
    let inliner = rust_inline::CssInliner::new(options);
    let output = without_gvl(|| inline_many_fragments_impl(&htmls, &css, &inliner))
        .map_err(InlineErrorWrapper)?;
    warn_default_changes(&inliner)?;
    Ok(output)
}

fn inline_many_fragments_impl(
    htmls: &[String],
    css: &str,
    inliner: &rust_inline::CssInliner<'static>,
) -> Result<Vec<String>, rust_inline::InlineError> {
    htmls
        .par_iter()
        .map(|html| inliner.inline_fragment(html, css))
        .collect()
}

#[magnus::init(name = "css_inline")]
#[allow(unsafe_code)]
fn init(ruby: &Ruby) -> RubyResult<()> {
    // SAFETY: called before defining methods; the only global state is the exception classes, created below on load
    unsafe { rb_sys::rb_ext_ractor_safe(true) };
    let module = ruby.define_module("CSSInline")?;
    let version = ruby.str_new(env!("CARGO_PKG_VERSION"));
    version.freeze();
    module.const_set("VERSION", version)?;

    module.define_module_function("inline", function!(inline, -1))?;
    module.define_module_function("inline_fragment", function!(inline_fragment, -1))?;
    module.define_module_function("inline_many", function!(inline_many, -1))?;
    module.define_module_function(
        "inline_many_fragments",
        function!(inline_many_fragments, -1),
    )?;

    let class = module.define_class("CSSInliner", ruby.class_object())?;
    class.define_alloc_func::<CSSInliner>();
    class.define_method("initialize", method!(CSSInliner::initialize, -1))?;
    class.define_method("initialize_copy", method!(CSSInliner::initialize_copy, 1))?;
    class.define_method("inline", method!(CSSInliner::inline, 1))?;
    class.define_method("inline_fragment", method!(CSSInliner::inline_fragment, 2))?;
    class.define_method("inline_many", method!(CSSInliner::inline_many, 1))?;
    class.define_method(
        "inline_many_fragments",
        method!(CSSInliner::inline_many_fragments, 2),
    )?;

    let class = module.define_class("StylesheetCache", ruby.class_object())?;
    class.define_alloc_func::<StylesheetCache>();
    class.define_method("initialize", method!(StylesheetCache::initialize, -1))?;
    class.define_method(
        "initialize_copy",
        method!(StylesheetCache::initialize_copy, 1),
    )?;

    for error in [
        &MISSING_STYLESHEET_ERROR,
        &IO_ERROR,
        &NETWORK_ERROR,
        &UNSUPPORTED_FRAGMENT_OPTION_ERROR,
        &INVALID_URL_ERROR,
    ] {
        ruby.get_inner(error);
    }
    Ok(())
}
