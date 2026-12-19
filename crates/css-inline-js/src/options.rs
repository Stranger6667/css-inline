use crate::errors::{JsError, UrlError, generic_failure};
#[cfg(not(target_arch = "wasm32"))]
use napi::{
    Status, ValueType,
    bindgen_prelude::{FromNapiValue, Object, TypeName, sys},
};
#[cfg(not(target_arch = "wasm32"))]
use napi_derive::napi;
use std::borrow::Cow;
#[cfg(target_arch = "wasm32")]
use std::io::{Error, ErrorKind};
#[cfg(target_arch = "wasm32")]
use std::sync::Arc;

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
    "minifyCss",
    "baseUrl",
    "extraCss",
    "preallocateNodeCapacity",
    "cssToAttributes",
    "resolveCssVariables",
    "mediaType",
    "keepClasses",
    "keepIds",
    "keepImportant",
    "rewriteUrlsAgainst",
    "templateSyntax",
    "templateDelimiters",
];

/// Removed option names and what replaces each, as written in JavaScript.
const REMOVED_OPTIONS: &[RemovedOption] = &[
    RemovedOption {
        name: "inlineStyleTags",
        replacement: "`styleTags`",
    },
    RemovedOption {
        name: "keepStyleTags",
        replacement: "`styleTags: \"keep\"`, or `keepUninlinedCss: \"all\"` with inlining",
    },
    RemovedOption {
        name: "keepLinkTags",
        replacement: "`linkTags: \"keep\"`",
    },
    RemovedOption {
        name: "keepAtRules",
        replacement: "`keepUninlinedCss: \"at_rules\"`",
    },
    RemovedOption {
        name: "loadRemoteStylesheets",
        replacement: "`linkTags`",
    },
    RemovedOption {
        name: "removeInlinedSelectors",
        replacement: "`keepUninlinedCss: \"all\"`",
    },
    RemovedOption {
        name: "removeUnusedAtRules",
        replacement: "`keepUninlinedCss: \"used_at_rules\"` or `keepUninlinedCss: \"used\"`",
    },
    RemovedOption {
        name: "applyWidthAttributes",
        replacement: "`cssToAttributes`",
    },
    RemovedOption {
        name: "applyHeightAttributes",
        replacement: "`cssToAttributes`",
    },
];

struct RemovedOption {
    name: &'static str,
    replacement: &'static str,
}

pub(crate) fn check_option_names(
    names: impl IntoIterator<Item = String>,
) -> std::result::Result<(), String> {
    for name in names {
        if OPTION_NAMES.contains(&name.as_str()) {
            continue;
        }
        if let Some(removed) = REMOVED_OPTIONS.iter().find(|removed| removed.name == name) {
            return Err(format!("`{name}` was removed; use {}", removed.replacement));
        }
        return Err(format!("unknown option `{name}`"));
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
    /// What happens to `<link>` tags and their CSS, with the same values as `styleTags`; `keep` by
    /// default.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        napi(ts_type = "'keep' | 'remove' | 'inline'")
    )]
    pub link_tags: Option<String>,
    /// Which CSS that was not inlined stays in the output: `none`, `at_rules` (default),
    /// `used_at_rules`, `all` or `used`.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        napi(ts_type = "'none' | 'at_rules' | 'used_at_rules' | 'all' | 'used'")
    )]
    pub keep_uninlined_css: Option<String>,
    /// Remove trailing semicolons and spaces between properties and values.
    pub minify_css: Option<bool>,
    /// Used for loading external stylesheets via relative URLs with `linkTags: "inline"`; without
    /// `linkTags`, inlining fails.
    pub base_url: Option<String>,
    /// Additional CSS to inline.
    pub extra_css: Option<String>,
    /// Pre-allocate capacity for HTML nodes during parsing.
    /// It can improve performance when you have an estimate of the number of nodes in your HTML document.
    pub preallocate_node_capacity: Option<u32>,
    /// Add HTML attributes that repeat inlined CSS, such as `bgcolor` and `align`, for email
    /// clients that ignore it.
    pub css_to_attributes: Option<bool>,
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
        let mut options = css_inline::InlineOptions::default()
            .minify_css(value.minify_css.unwrap_or(false))
            .base_url(parse_url(value.base_url)?)
            .extra_css(value.extra_css.map(Cow::Owned))
            .preallocate_node_capacity(preallocate_node_capacity)
            .css_to_attributes(value.css_to_attributes.unwrap_or(false))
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
        if let Some(handling) = tag_handling(value.style_tags)? {
            options = options.style_tags(handling);
        }
        if let Some(handling) = tag_handling(value.link_tags)? {
            options = options.link_tags(handling);
            // Stylesheets load through `fetch` in the browser
            #[cfg(target_arch = "wasm32")]
            if handling == css_inline::TagHandling::Inline {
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
                options = options.resolver(Arc::new(WasmResolver));
            }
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
