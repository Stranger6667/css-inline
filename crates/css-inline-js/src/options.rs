use crate::errors::{JsError, UrlError, generic_failure};
#[cfg(not(target_arch = "wasm32"))]
use napi::{
    Status, ValueType,
    bindgen_prelude::{FromNapiValue, Object, TypeName, sys},
};
#[cfg(not(target_arch = "wasm32"))]
use napi_derive::napi;
#[cfg(target_arch = "wasm32")]
use std::io::{Error, ErrorKind};
use std::{borrow::Cow, sync::Arc};

/// Whether `location` has the `http` or `https` scheme.
#[cfg(target_arch = "wasm32")]
fn is_http_url(location: &str) -> bool {
    let location = location.as_bytes();
    location
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"http:"))
        || location
            .get(..6)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"https:"))
}

fn parse_url(url: Option<String>) -> std::result::Result<Option<css_inline::Url>, JsError> {
    Ok(if let Some(url) = url {
        Some(css_inline::Url::parse(url.as_str()).map_err(|error| UrlError { error, url })?)
    } else {
        None
    })
}

/// Parse a URL that relative URLs are resolved against.
fn parse_base_url(url: Option<String>) -> std::result::Result<Option<css_inline::Url>, JsError> {
    Ok(if let Some(url) = url {
        let parsed = css_inline::Url::parse(url.as_str()).map_err(|error| UrlError {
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
    delimiters: Option<Vec<Vec<String>>>,
) -> std::result::Result<Vec<css_inline::TemplateSyntax>, JsError> {
    let mut syntax = Vec::new();
    for name in names.unwrap_or_default() {
        syntax.push(
            name.parse()
                .map_err(|error: css_inline::ParseTemplateSyntaxError| {
                    generic_failure(&error.to_string())
                })?,
        );
    }
    for pair in delimiters.unwrap_or_default() {
        let [start, end] = <[String; 2]>::try_from(pair).map_err(|_| {
            generic_failure("templateDelimiters entries must be [start, end] pairs")
        })?;
        syntax.push(css_inline::TemplateSyntax::custom(start, end));
    }
    Ok(syntax)
}

/// What happens to `<style>` or `<link>` tags, from its name.
fn tag_handling(
    name: Option<String>,
) -> std::result::Result<Option<css_inline::TagHandling>, JsError> {
    name.map(|name| {
        name.parse()
            .map_err(|error: css_inline::ParseTagHandlingError| generic_failure(&error.to_string()))
    })
    .transpose()
}

/// Which CSS that was not inlined stays in the output, from its name.
fn keep_uninlined_css(
    name: Option<String>,
) -> std::result::Result<Option<css_inline::KeepUninlinedCss>, JsError> {
    name.map(|name| {
        name.parse()
            .map_err(|error: css_inline::ParseKeepUninlinedCssError| {
                generic_failure(&error.to_string())
            })
    })
    .transpose()
}

/// Names of the `Options` fields as written in JavaScript.
const OPTION_NAMES: &[&str] = &[
    "styleTags",
    "linkTags",
    "keepUninlinedCss",
    "inlineStyleTags",
    "keepStyleTags",
    "keepLinkTags",
    "keepAtRules",
    "minifyCss",
    "baseUrl",
    "loadRemoteStylesheets",
    "extraCss",
    "preallocateNodeCapacity",
    "removeInlinedSelectors",
    "cssToAttributes",
    "applyWidthAttributes",
    "applyHeightAttributes",
    "resolveCssVariables",
    "mediaType",
    "keepClasses",
    "removeUnusedAtRules",
    "keepIds",
    "keepImportant",
    "rewriteUrlsAgainst",
    "templateSyntax",
    "templateDelimiters",
];

pub(crate) fn check_option_names(
    names: impl IntoIterator<Item = String>,
) -> std::result::Result<(), String> {
    for name in names {
        if !OPTION_NAMES.contains(&name.as_str()) {
            return Err(format!("unknown option `{name}`"));
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(target_arch = "wasm32"), napi(object))]
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default)]
pub struct StylesheetCache {
    /// Cache size.
    pub size: u32,
}

#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Deserialize),
    serde(default, rename_all = "camelCase")
)]
#[cfg_attr(not(target_arch = "wasm32"), napi(object, js_name = "InlineOptions"))]
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default)]
pub struct Options {
    /// What happens to `<style>` tags and their CSS: `keep`, `remove` or `inline` (default).
    #[cfg_attr(
        not(target_arch = "wasm32"),
        napi(ts_type = "'keep' | 'remove' | 'inline'")
    )]
    pub style_tags: Option<String>,
    /// What happens to `<link>` tags and their CSS, with the same values as `styleTags`.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        napi(ts_type = "'keep' | 'remove' | 'inline'")
    )]
    pub link_tags: Option<String>,
    /// Which CSS that was not inlined stays in the output: `none` (default), `at_rules`,
    /// `used_at_rules`, `all` or `used`.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        napi(ts_type = "'none' | 'at_rules' | 'used_at_rules' | 'all' | 'used'")
    )]
    pub keep_uninlined_css: Option<String>,
    /// Whether to inline CSS from "style" tags.
    ///
    /// Sometimes HTML may include a lot of boilerplate styles, that are not applicable in every
    /// scenario, and it is useful to ignore them and use `extraCss` instead.
    ///
    /// @deprecated Use `styleTags`: `"inline"` for `true`, `"remove"` or `"keep"` for `false`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub inline_style_tags: Option<bool>,
    /// Keep "style" tags after inlining.
    ///
    /// @deprecated Use `styleTags: "keep"` without inlining, or `keepUninlinedCss: "all"` with it (`"used"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub keep_style_tags: Option<bool>,
    /// Keep "link" tags after inlining.
    ///
    /// @deprecated Use `linkTags`: `"keep"` keeps the tag without loading the stylesheet, `"inline"` loads it and removes the tag; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub keep_link_tags: Option<bool>,
    /// Keep "at-rules" after inlining.
    ///
    /// @deprecated Use `keepUninlinedCss: "at_rules"` (`"used_at_rules"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub keep_at_rules: Option<bool>,
    /// Remove trailing semicolons and spaces between properties and values.
    pub minify_css: Option<bool>,
    /// Used for loading external stylesheets via relative URLs.
    pub base_url: Option<String>,
    /// Whether remote stylesheets should be loaded or not.
    ///
    /// @deprecated Use `linkTags`: `"inline"` for `true`, `"remove"` or `"keep"` for `false`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub load_remote_stylesheets: Option<bool>,
    /// Additional CSS to inline.
    pub extra_css: Option<String>,
    /// Pre-allocate capacity for HTML nodes during parsing.
    /// It can improve performance when you have an estimate of the number of nodes in your HTML document.
    pub preallocate_node_capacity: Option<u32>,
    /// Remove selectors that were successfully inlined from inline `<style>` blocks.
    ///
    /// @deprecated Use `keepUninlinedCss: "all"` (`"used"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub remove_inlined_selectors: Option<bool>,
    /// Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email
    /// clients that ignore it.
    pub css_to_attributes: Option<bool>,
    /// Apply `width` HTML attributes from CSS `width` properties on supported elements.
    ///
    /// This is useful for email compatibility with clients like Outlook that ignore CSS width.
    /// Supported elements: `table`, `td`, `th`, `img`.
    ///
    /// @deprecated Use `cssToAttributes`
    pub apply_width_attributes: Option<bool>,
    /// Apply `height` HTML attributes from CSS `height` properties on supported elements.
    ///
    /// This is useful for email compatibility with clients like Outlook that ignore CSS height.
    /// Supported elements: `table`, `td`, `th`, `img`.
    ///
    /// @deprecated Use `cssToAttributes`
    pub apply_height_attributes: Option<bool>,
    /// Substitute `var()` references with the values of the custom properties they refer to
    /// and drop the `--*` declarations from the inlined styles.
    ///
    /// Email clients do not support custom properties; this makes the output work without them.
    pub resolve_css_variables: Option<bool>,
    /// Inline rules from `@media` blocks that apply to this media type, e.g. `print`.
    ///
    /// Queries with media features, such as `(min-width: 600px)`, never apply.
    pub media_type: Option<String>,
    /// Keep `class` attributes in the output.
    pub keep_classes: Option<bool>,
    /// Remove rules that match no element from the conditional at-rules (`@media`, `@supports`, ...) kept in the output.
    ///
    /// @deprecated Use `keepUninlinedCss: "used_at_rules"` or `"used"`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0
    pub remove_unused_at_rules: Option<bool>,
    /// Keep `id` attributes in the output.
    pub keep_ids: Option<bool>,
    /// Keep `!important` in declarations inlined from stylesheets.
    pub keep_important: Option<bool>,
    /// Rewrite relative URLs to absolute ones against this base.
    pub rewrite_urls_against: Option<String>,
    /// Keep template code in these syntaxes as written: `handlebars`, `jinja`, `erb`, `php`,
    /// `blade` or `freemarker`.
    pub template_syntax: Option<Vec<String>>,
    /// Keep template code between these start and end delimiters as written.
    #[cfg_attr(not(target_arch = "wasm32"), napi(ts_type = "Array<[string, string]>"))]
    pub template_delimiters: Option<Vec<Vec<String>>>,
}

/// `Options` that reject property names `Options` does not define.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct CheckedOptions(pub Options);

#[cfg(not(target_arch = "wasm32"))]
impl TypeName for CheckedOptions {
    fn type_name() -> &'static str {
        Options::type_name()
    }

    fn value_type() -> ValueType {
        ValueType::Object
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FromNapiValue for CheckedOptions {
    unsafe fn from_napi_value(env: sys::napi_env, napi_val: sys::napi_value) -> napi::Result<Self> {
        let object = unsafe { Object::from_napi_value(env, napi_val)? };
        let names = Object::keys(&object)?;
        if names.iter().any(|name| name == "cache") {
            // A function builds a new inliner per call, so its cache would always start empty
            return Err(napi::Error::new(
                Status::InvalidArg,
                "`cache` is only supported by `CssInliner`",
            ));
        }
        check_option_names(names)
            .map_err(|message| napi::Error::new(Status::InvalidArg, message))?;
        Ok(Self(unsafe { Options::from_napi_value(env, napi_val)? }))
    }
}

/// Options of `CssInliner`, which keeps its stylesheet cache across calls.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct InlinerOptions {
    pub options: Options,
    pub cache: Option<StylesheetCache>,
}

#[cfg(not(target_arch = "wasm32"))]
impl TypeName for InlinerOptions {
    fn type_name() -> &'static str {
        "CssInlinerOptions"
    }

    fn value_type() -> ValueType {
        ValueType::Object
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FromNapiValue for InlinerOptions {
    unsafe fn from_napi_value(env: sys::napi_env, napi_val: sys::napi_value) -> napi::Result<Self> {
        let object = unsafe { Object::from_napi_value(env, napi_val)? };
        check_option_names(
            Object::keys(&object)?
                .into_iter()
                .filter(|name| name != "cache"),
        )
        .map_err(|message| napi::Error::new(Status::InvalidArg, message))?;
        Ok(Self {
            options: unsafe { Options::from_napi_value(env, napi_val)? },
            cache: object.get::<Option<StylesheetCache>>("cache")?.flatten(),
        })
    }
}

impl TryFrom<Options> for css_inline::InlineOptions<'_> {
    type Error = JsError;

    fn try_from(value: Options) -> std::result::Result<Self, Self::Error> {
        let preallocate_node_capacity = if let Some(capacity) = value.preallocate_node_capacity {
            usize::try_from(capacity).map_err(|_| generic_failure("Invalid capacity"))?
        } else {
            32
        };
        let resolver: Arc<dyn css_inline::StylesheetResolver> = {
            #[cfg(target_arch = "wasm32")]
            {
                #[derive(Debug, Default)]
                pub struct WasmResolver;

                impl css_inline::StylesheetResolver for WasmResolver {
                    fn retrieve(&self, location: &str) -> css_inline::Result<String> {
                        let message = if is_http_url(location) {
                            format!(
                                "Loading remote stylesheets is not supported on WASM: {location}"
                            )
                        } else {
                            format!("Loading local files is not supported on WASM: {location}")
                        };
                        Err(Error::new(ErrorKind::Unsupported, message).into())
                    }
                    fn retrieve_async<'a>(
                        &'a self,
                        location: &'a str,
                    ) -> css_inline::RetrieveFuture<'a> {
                        Box::pin(async move {
                            if is_http_url(location) {
                                css_inline::DefaultStylesheetResolver::new()
                                    .retrieve_async(location)
                                    .await
                            } else {
                                self.retrieve(location)
                            }
                        })
                    }
                }
                Arc::new(WasmResolver)
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                Arc::new(css_inline::DefaultStylesheetResolver::new())
            }
        };
        #[allow(deprecated)]
        let mut options = css_inline::InlineOptions::default()
            .minify_css(value.minify_css.unwrap_or(false))
            .base_url(parse_url(value.base_url)?)
            .extra_css(value.extra_css.map(Cow::Owned))
            .preallocate_node_capacity(preallocate_node_capacity)
            .resolver(resolver)
            .css_to_attributes(value.css_to_attributes.unwrap_or(false))
            .apply_width_attributes(value.apply_width_attributes.unwrap_or(false))
            .apply_height_attributes(value.apply_height_attributes.unwrap_or(false))
            .resolve_css_variables(value.resolve_css_variables.unwrap_or(false))
            .keep_classes(value.keep_classes.unwrap_or(true))
            .keep_ids(value.keep_ids.unwrap_or(true))
            .keep_important(value.keep_important.unwrap_or(true))
            .rewrite_urls_against(parse_base_url(value.rewrite_urls_against)?);
        options = options
            .media_type(value.media_type.map(Cow::Owned))
            .template_syntax(template_syntax(
                value.template_syntax,
                value.template_delimiters,
            )?);
        #[allow(deprecated)]
        {
            if let Some(enabled) = value.inline_style_tags {
                options = options.inline_style_tags(enabled);
            }
            if let Some(enabled) = value.keep_style_tags {
                options = options.keep_style_tags(enabled);
            }
            if let Some(enabled) = value.keep_link_tags {
                options = options.keep_link_tags(enabled);
            }
            if let Some(enabled) = value.keep_at_rules {
                options = options.keep_at_rules(enabled);
            }
            if let Some(enabled) = value.load_remote_stylesheets {
                options = options.load_remote_stylesheets(enabled);
            }
            if let Some(enabled) = value.remove_inlined_selectors {
                options = options.remove_inlined_selectors(enabled);
            }
            if let Some(enabled) = value.remove_unused_at_rules {
                options = options.remove_unused_at_rules(enabled);
            }
        }
        if let Some(handling) = tag_handling(value.style_tags)? {
            options = options.style_tags(handling);
        }
        if let Some(handling) = tag_handling(value.link_tags)? {
            options = options.link_tags(handling);
        }
        if let Some(kept) = keep_uninlined_css(value.keep_uninlined_css)? {
            options = options.keep_uninlined_css(kept);
        }
        Ok(options)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl TryFrom<InlinerOptions> for css_inline::InlineOptions<'_> {
    type Error = JsError;

    fn try_from(value: InlinerOptions) -> std::result::Result<Self, Self::Error> {
        let mut options: Self = value.options.try_into()?;
        if let Some(cache) = value.cache {
            let size = std::num::NonZeroUsize::new(cache.size as usize).ok_or_else(|| {
                generic_failure("Cache size must be an integer greater than zero")
            })?;
            options = options.cache(css_inline::StylesheetCache::new(size));
        }
        Ok(options)
    }
}
