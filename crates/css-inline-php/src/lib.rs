#![cfg_attr(windows, feature(abi_vectorcall))]
#![allow(non_snake_case)]

use std::{borrow::Cow, num::NonZeroUsize};

use ext_php_rs::{
    exception::PhpException, flags::ClassFlags, prelude::*, types::ArrayKey, zend::ce,
};
use rayon::prelude::*;

#[php_const]
#[php(name = "CssInline\\VERSION")]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[php_class]
#[php(name = "CssInline\\InlineError")]
#[php(extends(ce = ce::exception, stub = "\\Exception"))]
#[derive(Default)]
pub struct InlineError;

#[php_class]
#[php(name = "CssInline\\MissingStylesheetError")]
#[php(extends(InlineError))]
#[derive(Default)]
pub struct MissingStylesheetError;

#[php_class]
#[php(name = "CssInline\\IoError")]
#[php(extends(InlineError))]
#[derive(Default)]
pub struct IoError;

#[php_class]
#[php(name = "CssInline\\NetworkError")]
#[php(extends(InlineError))]
#[derive(Default)]
pub struct NetworkError;

#[php_class]
#[php(name = "CssInline\\UnsupportedFragmentOptionError")]
#[php(extends(InlineError))]
#[derive(Default)]
pub struct UnsupportedFragmentOptionError;

#[php_class]
#[php(name = "CssInline\\InvalidUrlError")]
#[php(extends(InlineError))]
#[derive(Default)]
pub struct InvalidUrlError;

#[allow(deprecated)]
fn from_error(error: css_inline::InlineError) -> PhpException {
    let message = error.to_string();
    match error {
        css_inline::InlineError::MissingStylesheet { .. } => {
            PhpException::from_class::<MissingStylesheetError>(message)
        }
        css_inline::InlineError::Io(_) => PhpException::from_class::<IoError>(message),
        css_inline::InlineError::Network { .. } => {
            PhpException::from_class::<NetworkError>(message)
        }
        css_inline::InlineError::UnsupportedFragmentOption => {
            PhpException::from_class::<UnsupportedFragmentOptionError>(message)
        }
        css_inline::InlineError::ConflictingOptions { .. } => value_error(&message),
        _ => unreachable!("every `InlineError` variant has an exception class"),
    }
}

fn inline_each<'a>(
    htmls: Vec<(ArrayKey<'a>, String)>,
    inline: impl Fn(&str) -> Result<String, css_inline::InlineError> + Sync,
) -> PhpResult<Vec<(ArrayKey<'a>, String)>> {
    let (keys, htmls): (Vec<_>, Vec<_>) = htmls.into_iter().unzip();
    let inlined = htmls
        .par_iter()
        .map(|html| inline(html))
        .collect::<Result<Vec<_>, _>>()
        .map_err(from_error)?;
    Ok(keys.into_iter().zip(inlined).collect())
}

fn value_error(message: &str) -> PhpException {
    PhpException::new(message.to_string(), 0, ce::value_error())
}

/// Template syntaxes from preset names and start and end delimiter pairs.
fn template_syntax(
    names: Option<Vec<String>>,
    delimiters: Option<Vec<Vec<String>>>,
) -> PhpResult<Vec<css_inline::TemplateSyntax>> {
    let mut syntax = Vec::new();
    for name in names.unwrap_or_default() {
        syntax.push(
            name.parse()
                .map_err(|error: css_inline::ParseTemplateSyntaxError| {
                    value_error(&error.to_string())
                })?,
        );
    }
    for pair in delimiters.unwrap_or_default() {
        let [start, end] = <[String; 2]>::try_from(pair)
            .map_err(|_| value_error("templateDelimiters entries must be [start, end] pairs"))?;
        syntax.push(css_inline::TemplateSyntax::custom(start, end));
    }
    Ok(syntax)
}

/// What happens to `<style>` or `<link>` tags, from its name.
fn tag_handling(name: Option<String>) -> PhpResult<Option<css_inline::TagHandling>> {
    name.map(|name| {
        name.parse()
            .map_err(|error: css_inline::ParseTagHandlingError| value_error(&error.to_string()))
    })
    .transpose()
}

/// Which CSS that was not inlined stays in the output, from its name.
fn keep_uninlined_css(name: Option<String>) -> PhpResult<Option<css_inline::KeepUninlinedCss>> {
    name.map(|name| {
        name.parse()
            .map_err(|error: css_inline::ParseKeepUninlinedCssError| {
                value_error(&error.to_string())
            })
    })
    .transpose()
}

fn from_url_error(error: url::ParseError) -> PhpException {
    PhpException::from_class::<InvalidUrlError>(error.to_string())
}

#[php_class]
#[php(name = "CssInline\\StylesheetCache")]
#[php(flags = ClassFlags::Final)]
pub struct StylesheetCache {
    size: NonZeroUsize,
}

#[php_impl]
impl StylesheetCache {
    pub fn __construct(size: usize) -> PhpResult<StylesheetCache> {
        let size = NonZeroUsize::new(size)
            .ok_or_else(|| value_error("Cache size must be an integer greater than zero"))?;
        Ok(StylesheetCache { size })
    }
}

#[php_class]
#[php(name = "CssInline\\CssInliner")]
#[php(flags = ClassFlags::Final)]
pub struct CssInliner {
    inner: css_inline::CssInliner<'static>,
}

#[php_impl]
impl CssInliner {
    #[php(defaults(
        inlineStyleTags = None,
        keepStyleTags = None,
        keepLinkTags = None,
        keepAtRules = None,
        minifyCss = false,
        loadRemoteStylesheets = None,
        baseUrl = None,
        extraCss = None,
        preallocateNodeCapacity = 32,
        removeInlinedSelectors = None,
        cssToAttributes = false,
        applyWidthAttributes = false,
        applyHeightAttributes = false,
        resolveCssVariables = false,
        mediaType = None,
        keepClasses = true,
        removeUnusedAtRules = None,
        keepIds = true,
        keepImportant = true,
        rewriteUrlsAgainst = None,
        templateSyntax = None,
        templateDelimiters = None,
        styleTags = None,
        linkTags = None,
        keepUninlinedCss = None,
    ))]
    #[php(optional = inlineStyleTags)]
    #[allow(clippy::too_many_arguments)]
    pub fn __construct(
        inlineStyleTags: Option<bool>,
        keepStyleTags: Option<bool>,
        keepLinkTags: Option<bool>,
        keepAtRules: Option<bool>,
        minifyCss: bool,
        loadRemoteStylesheets: Option<bool>,
        baseUrl: Option<String>,
        extraCss: Option<String>,
        preallocateNodeCapacity: i64,
        cache: Option<&StylesheetCache>,
        removeInlinedSelectors: Option<bool>,
        cssToAttributes: bool,
        applyWidthAttributes: bool,
        applyHeightAttributes: bool,
        resolveCssVariables: bool,
        mediaType: Option<String>,
        keepClasses: bool,
        removeUnusedAtRules: Option<bool>,
        keepIds: bool,
        keepImportant: bool,
        rewriteUrlsAgainst: Option<String>,
        templateSyntax: Option<Vec<String>>,
        templateDelimiters: Option<Vec<Vec<String>>>,
        styleTags: Option<String>,
        linkTags: Option<String>,
        keepUninlinedCss: Option<String>,
    ) -> PhpResult<CssInliner> {
        if preallocateNodeCapacity < 0 {
            return Err(value_error(
                "preallocateNodeCapacity must be a non-negative integer",
            ));
        }

        let base_url = if let Some(url) = baseUrl {
            Some(css_inline::Url::parse(&url).map_err(from_url_error)?)
        } else {
            None
        };

        let rewrite_urls_against = if let Some(url) = rewriteUrlsAgainst {
            let url = css_inline::Url::parse(&url).map_err(from_url_error)?;
            if url.cannot_be_a_base() {
                return Err(from_url_error(
                    url::ParseError::RelativeUrlWithCannotBeABaseBase,
                ));
            }
            Some(url)
        } else {
            None
        };

        #[allow(clippy::cast_sign_loss, deprecated)]
        let mut options = css_inline::InlineOptions::default()
            .minify_css(minifyCss)
            .base_url(base_url)
            .extra_css(extraCss.map(Cow::Owned))
            .preallocate_node_capacity(preallocateNodeCapacity as usize)
            .cache(cache.map(|cache| css_inline::StylesheetCache::new(cache.size)))
            .css_to_attributes(cssToAttributes)
            .apply_width_attributes(applyWidthAttributes)
            .apply_height_attributes(applyHeightAttributes)
            .resolve_css_variables(resolveCssVariables)
            .keep_classes(keepClasses)
            .keep_ids(keepIds)
            .keep_important(keepImportant)
            .rewrite_urls_against(rewrite_urls_against)
            .media_type(mediaType.map(Cow::Owned))
            .template_syntax(template_syntax(templateSyntax, templateDelimiters)?);
        #[allow(deprecated)]
        {
            if let Some(enabled) = inlineStyleTags {
                options = options.inline_style_tags(enabled);
            }
            if let Some(enabled) = keepStyleTags {
                options = options.keep_style_tags(enabled);
            }
            if let Some(enabled) = keepLinkTags {
                options = options.keep_link_tags(enabled);
            }
            if let Some(enabled) = keepAtRules {
                options = options.keep_at_rules(enabled);
            }
            if let Some(enabled) = loadRemoteStylesheets {
                options = options.load_remote_stylesheets(enabled);
            }
            if let Some(enabled) = removeInlinedSelectors {
                options = options.remove_inlined_selectors(enabled);
            }
            if let Some(enabled) = removeUnusedAtRules {
                options = options.remove_unused_at_rules(enabled);
            }
        }
        if let Some(handling) = tag_handling(styleTags)? {
            options = options.style_tags(handling);
        }
        if let Some(handling) = tag_handling(linkTags)? {
            options = options.link_tags(handling);
        }
        if let Some(kept) = keep_uninlined_css(keepUninlinedCss)? {
            options = options.keep_uninlined_css(kept);
        }

        Ok(CssInliner {
            inner: css_inline::CssInliner::new(options),
        })
    }

    pub fn inline(&self, html: &str) -> PhpResult<String> {
        self.inner.inline(html).map_err(from_error)
    }

    #[php(name = "inlineFragment")]
    pub fn inline_fragment(&self, html: &str, css: &str) -> PhpResult<String> {
        self.inner.inline_fragment(html, css).map_err(from_error)
    }

    #[php(name = "inlineMany")]
    pub fn inline_many<'a>(
        &self,
        htmls: Vec<(ArrayKey<'a>, String)>,
    ) -> PhpResult<Vec<(ArrayKey<'a>, String)>> {
        inline_each(htmls, |html| self.inner.inline(html))
    }

    #[php(name = "inlineManyFragments")]
    pub fn inline_many_fragments<'a>(
        &self,
        htmls: Vec<(ArrayKey<'a>, String)>,
        css: &str,
    ) -> PhpResult<Vec<(ArrayKey<'a>, String)>> {
        inline_each(htmls, |html| self.inner.inline_fragment(html, css))
    }
}

#[php_function]
#[php(name = "CssInline\\inline")]
pub fn inline(html: &str) -> PhpResult<String> {
    css_inline::inline(html).map_err(from_error)
}

#[php_function]
#[php(name = "CssInline\\inlineFragment")]
pub fn inline_fragment(html: &str, css: &str) -> PhpResult<String> {
    css_inline::inline_fragment(html, css).map_err(from_error)
}

#[php_function]
#[php(name = "CssInline\\inlineMany")]
pub fn inline_many(htmls: Vec<(ArrayKey<'_>, String)>) -> PhpResult<Vec<(ArrayKey<'_>, String)>> {
    let inliner = css_inline::CssInliner::default();
    inline_each(htmls, |html| inliner.inline(html))
}

#[php_function]
#[php(name = "CssInline\\inlineManyFragments")]
pub fn inline_many_fragments<'a>(
    htmls: Vec<(ArrayKey<'a>, String)>,
    css: &str,
) -> PhpResult<Vec<(ArrayKey<'a>, String)>> {
    let inliner = css_inline::CssInliner::default();
    inline_each(htmls, |html| inliner.inline_fragment(html, css))
}

#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    module
        .name("css_inline")
        .constant(wrap_constant!(VERSION))
        .class::<InlineError>()
        .class::<MissingStylesheetError>()
        .class::<IoError>()
        .class::<NetworkError>()
        .class::<UnsupportedFragmentOptionError>()
        .class::<InvalidUrlError>()
        .class::<StylesheetCache>()
        .class::<CssInliner>()
        .function(wrap_function!(inline))
        .function(wrap_function!(inline_fragment))
        .function(wrap_function!(inline_many))
        .function(wrap_function!(inline_many_fragments))
}
