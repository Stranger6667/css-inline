use core::fmt;
use css_inline::{CssInliner, KeepUninlinedCss, StylesheetCache, TagHandling, TemplateSyntax};
use jni::{
    Env, EnvUnowned,
    errors::{ErrorPolicy, Result as JNIResult},
    jni_sig, jni_str,
    objects::{JClass, JObject, JObjectArray, JString},
    strings::{JNIStr, JNIString},
    sys::jlong,
};
use rayon::prelude::*;
use std::{any::Any, borrow::Cow, num::NonZeroUsize};

trait JNIExt {
    fn get_rust_string(&mut self, obj: &JString) -> JNIResult<String>;
    fn get_bool_field(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<bool>;
    fn get_bool_field_opt(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<Option<bool>>;
    fn get_int_field(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<i32>;
    fn get_string_field_opt(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<Option<String>>;
}

impl<'a> JNIExt for Env<'a> {
    fn get_rust_string(&mut self, obj: &JString) -> JNIResult<String> {
        Ok(obj.mutf8_chars(self)?.to_string())
    }

    fn get_bool_field(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<bool> {
        self.get_field(obj, name, jni_sig!("Z"))?.z()
    }

    fn get_bool_field_opt(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<Option<bool>> {
        let value = self
            .get_field(obj, name, jni_sig!("Ljava/lang/Boolean;"))?
            .l()?;
        if value.is_null() {
            Ok(None)
        } else {
            self.call_method(&value, jni_str!("booleanValue"), jni_sig!("()Z"), &[])?
                .z()
                .map(Some)
        }
    }

    fn get_int_field(&mut self, obj: &JObject, name: &JNIStr) -> JNIResult<i32> {
        self.get_field(obj, name, jni_sig!("I"))?.i()
    }

    fn get_string_field_opt(&mut self, cfg: &JObject, name: &JNIStr) -> JNIResult<Option<String>> {
        let value = self
            .get_field(cfg, name, jni_sig!("Ljava/lang/String;"))?
            .l()?;
        if value.is_null() {
            Ok(None)
        } else {
            let value = self.new_cast_local_ref::<JString>(&value)?;
            self.get_rust_string(&value).map(Some)
        }
    }
}

enum Error {
    Jni(jni::errors::Error),
    Inline(css_inline::InlineError),
    InvalidUrl {
        option: &'static str,
        error: url::ParseError,
        url: String,
    },
}

impl From<jni::errors::Error> for Error {
    fn from(value: jni::errors::Error) -> Self {
        Error::Jni(value)
    }
}

impl From<css_inline::InlineError> for Error {
    fn from(value: css_inline::InlineError) -> Self {
        Error::Inline(value)
    }
}

impl Error {
    #[allow(deprecated)]
    fn exception_class(&self) -> &'static JNIStr {
        match self {
            Error::Jni(_) => jni_str!("org/cssinline/CssInlineException"),
            Error::Inline(css_inline::InlineError::MissingStylesheet { .. }) => {
                jni_str!("org/cssinline/MissingStylesheetException")
            }
            Error::Inline(css_inline::InlineError::Io(_)) => jni_str!("org/cssinline/IoException"),
            Error::Inline(css_inline::InlineError::Network { .. }) => {
                jni_str!("org/cssinline/NetworkException")
            }
            Error::Inline(css_inline::InlineError::UnsupportedFragmentOption) => {
                jni_str!("org/cssinline/UnsupportedFragmentOptionException")
            }
            Error::Inline(css_inline::InlineError::ConflictingOptions { .. }) => {
                jni_str!("java/lang/IllegalArgumentException")
            }
            Error::Inline(_) => unreachable!("every `InlineError` variant has an exception class"),
            Error::InvalidUrl { .. } => jni_str!("org/cssinline/InvalidUrlException"),
        }
    }
}

impl fmt::Display for Error {
    #[allow(deprecated)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Jni(error) => error.fmt(f),
            Error::Inline(css_inline::InlineError::UnsupportedFragmentOption) => {
                f.write_str("`setKeepAtRules(true)` is not supported for fragment inlining")
            }
            Error::Inline(error) => error.fmt(f),
            Error::InvalidUrl { option, error, url } => write!(f, "{option}: {error}: {url}"),
        }
    }
}

/// Maps Rust errors & panics onto `CssInlineException` and its subclasses.
struct ThrowCssInlineException;

impl<T: Default> ErrorPolicy<T, Error> for ThrowCssInlineException {
    type Captures<'local: 'method, 'method> = ();

    fn on_error<'local: 'method, 'method>(
        env: &mut Env<'local>,
        _: &mut Self::Captures<'local, 'method>,
        error: Error,
    ) -> JNIResult<T> {
        throw(env, error.exception_class(), error.to_string())
    }

    fn on_panic<'local: 'method, 'method>(
        env: &mut Env<'local>,
        _: &mut Self::Captures<'local, 'method>,
        payload: Box<dyn Any + Send + 'static>,
    ) -> JNIResult<T> {
        let message = match payload.downcast_ref::<&'static str>() {
            Some(message) => (*message).to_string(),
            None => match payload.downcast_ref::<String>() {
                Some(message) => message.clone(),
                None => "Unknown panic".to_string(),
            },
        };
        throw(
            env,
            jni_str!("org/cssinline/CssInlineException"),
            format!("Panic: {message}"),
        )
    }
}

fn throw<T: Default>(env: &mut Env, class: &JNIStr, message: String) -> JNIResult<T> {
    if env.exception_check() {
        return Ok(T::default());
    }
    let exception = env.find_class(class)?;
    // `throw_new` reports the exception it just threw via `Err(JavaException)`
    let _ = env.throw_new(exception, JNIString::new(message));
    Ok(T::default())
}

fn parse_url(option: &'static str, url: String) -> Result<css_inline::Url, Error> {
    css_inline::Url::parse(&url).map_err(|error| Error::InvalidUrl { option, error, url })
}

fn get_string_array_field(
    env: &mut Env,
    cfg: &JObject,
    name: &JNIStr,
) -> Result<Vec<String>, Error> {
    let value = env
        .get_field(cfg, name, jni_sig!("[Ljava/lang/String;"))?
        .l()?;
    let array = env.new_cast_local_ref::<JObjectArray<JString>>(&value)?;
    get_rust_strings(env, &array)
}

fn build_inliner(env: &mut Env, cfg: &JObject) -> Result<CssInliner<'static>, Error> {
    let inline_style_tags = env.get_bool_field_opt(cfg, jni_str!("inlineStyleTags"))?;
    let keep_style_tags = env.get_bool_field_opt(cfg, jni_str!("keepStyleTags"))?;
    let keep_link_tags = env.get_bool_field_opt(cfg, jni_str!("keepLinkTags"))?;
    let keep_at_rules = env.get_bool_field_opt(cfg, jni_str!("keepAtRules"))?;
    let minify_css = env.get_bool_field(cfg, jni_str!("minifyCss"))?;
    let load_remote_stylesheets = env.get_bool_field_opt(cfg, jni_str!("loadRemoteStylesheets"))?;
    let cache_size = env.get_int_field(cfg, jni_str!("cacheSize"))?;
    let preallocate_node_capacity = env.get_int_field(cfg, jni_str!("preallocateNodeCapacity"))?;
    let remove_inlined_selectors =
        env.get_bool_field_opt(cfg, jni_str!("removeInlinedSelectors"))?;
    let css_to_attributes = env.get_bool_field(cfg, jni_str!("cssToAttributes"))?;
    let apply_width_attributes = env.get_bool_field(cfg, jni_str!("applyWidthAttributes"))?;
    let apply_height_attributes = env.get_bool_field(cfg, jni_str!("applyHeightAttributes"))?;
    let resolve_css_variables = env.get_bool_field(cfg, jni_str!("resolveCssVariables"))?;
    let keep_classes = env.get_bool_field(cfg, jni_str!("keepClasses"))?;
    let remove_unused_at_rules = env.get_bool_field_opt(cfg, jni_str!("removeUnusedAtRules"))?;
    let keep_ids = env.get_bool_field(cfg, jni_str!("keepIds"))?;
    let keep_important = env.get_bool_field(cfg, jni_str!("keepImportant"))?;

    let extra_css = env.get_string_field_opt(cfg, jni_str!("extraCss"))?;
    let base_url = env.get_string_field_opt(cfg, jni_str!("baseUrl"))?;
    let media_type = env.get_string_field_opt(cfg, jni_str!("mediaType"))?;
    let rewrite_urls_against = env.get_string_field_opt(cfg, jni_str!("rewriteUrlsAgainst"))?;
    let template_syntax = get_string_array_field(env, cfg, jni_str!("templateSyntax"))?;
    let template_delimiters = get_string_array_field(env, cfg, jni_str!("templateDelimiters"))?;
    let style_tags = env.get_string_field_opt(cfg, jni_str!("styleTags"))?;
    let link_tags = env.get_string_field_opt(cfg, jni_str!("linkTags"))?;
    let keep_uninlined_css = env.get_string_field_opt(cfg, jni_str!("keepUninlinedCss"))?;
    #[allow(deprecated)]
    let mut builder = CssInliner::options()
        .minify_css(minify_css)
        .extra_css(extra_css.map(Cow::Owned))
        .preallocate_node_capacity(preallocate_node_capacity as usize)
        .css_to_attributes(css_to_attributes)
        .apply_width_attributes(apply_width_attributes)
        .apply_height_attributes(apply_height_attributes)
        .resolve_css_variables(resolve_css_variables)
        .keep_classes(keep_classes)
        .keep_ids(keep_ids)
        .keep_important(keep_important)
        .media_type(media_type.map(Cow::Owned))
        .template_syntax(
            template_syntax
                .iter()
                .map(|name| {
                    name.parse::<TemplateSyntax>()
                        .expect("Names come from the `TemplateSyntax` enum")
                })
                .chain(
                    template_delimiters
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|[start, end]| TemplateSyntax::custom(start.as_str(), end.as_str())),
                ),
        );

    #[allow(deprecated)]
    {
        if let Some(enabled) = inline_style_tags {
            builder = builder.inline_style_tags(enabled);
        }
        if let Some(enabled) = keep_style_tags {
            builder = builder.keep_style_tags(enabled);
        }
        if let Some(enabled) = keep_link_tags {
            builder = builder.keep_link_tags(enabled);
        }
        if let Some(enabled) = keep_at_rules {
            builder = builder.keep_at_rules(enabled);
        }
        if let Some(enabled) = load_remote_stylesheets {
            builder = builder.load_remote_stylesheets(enabled);
        }
        if let Some(enabled) = remove_inlined_selectors {
            builder = builder.remove_inlined_selectors(enabled);
        }
        if let Some(enabled) = remove_unused_at_rules {
            builder = builder.remove_unused_at_rules(enabled);
        }
    }

    if let Some(name) = style_tags {
        builder = builder.style_tags(
            name.parse::<TagHandling>()
                .expect("Names come from the `TagHandling` enum"),
        );
    }

    if let Some(name) = link_tags {
        builder = builder.link_tags(
            name.parse::<TagHandling>()
                .expect("Names come from the `TagHandling` enum"),
        );
    }

    if let Some(name) = keep_uninlined_css {
        builder = builder.keep_uninlined_css(
            name.parse::<KeepUninlinedCss>()
                .expect("Names come from the `KeepUninlinedCss` enum"),
        );
    }

    if let Some(url) = base_url {
        builder = builder.base_url(parse_url("baseUrl", url)?);
    }

    if let Some(url) = rewrite_urls_against {
        let parsed = parse_url("rewriteUrlsAgainst", url.clone())?;
        if parsed.cannot_be_a_base() {
            return Err(Error::InvalidUrl {
                option: "rewriteUrlsAgainst",
                error: url::ParseError::RelativeUrlWithCannotBeABaseBase,
                url,
            });
        }
        builder = builder.rewrite_urls_against(parsed);
    }

    if cache_size > 0 {
        builder = builder.cache(StylesheetCache::new(
            NonZeroUsize::new(cache_size as usize).expect("Cache size is not null"),
        ));
    }

    Ok(builder.build())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInline_nativeInline<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    input: JString<'caller>,
    cfg: JObject<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let html = env.get_rust_string(&input)?;
        let inliner = build_inliner(env, &cfg)?;
        let out = inliner.inline(&html)?;
        Ok(JString::from_str(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInline_nativeInlineFragment<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    input: JString<'caller>,
    css: JString<'caller>,
    cfg: JObject<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let html = env.get_rust_string(&input)?;
        let css = env.get_rust_string(&css)?;
        let inliner = build_inliner(env, &cfg)?;
        let out = inliner.inline_fragment(&html, &css)?;
        Ok(JString::from_str(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

fn get_rust_strings(env: &mut Env, array: &JObjectArray<JString>) -> Result<Vec<String>, Error> {
    let length = array.len(env)?;
    let mut strings = Vec::with_capacity(length);
    for index in 0..length {
        let element = array.get_element(env, index)?;
        strings.push(env.get_rust_string(&element)?);
        // JNI frees local references only when the native call returns
        env.delete_local_ref(element);
    }
    Ok(strings)
}

fn new_string_array<'local>(
    env: &mut Env<'local>,
    strings: Vec<String>,
) -> Result<JObjectArray<'local, JString<'local>>, Error> {
    let array = JObjectArray::<JString>::new(env, strings.len(), JString::null())?;
    for (index, string) in strings.into_iter().enumerate() {
        let element = JString::from_str(env, string)?;
        array.set_element(env, index, &element)?;
        env.delete_local_ref(element);
    }
    Ok(array)
}

fn inline_many(inliner: &CssInliner<'_>, htmls: &[String]) -> Result<Vec<String>, Error> {
    htmls
        .par_iter()
        .map(|html| inliner.inline(html))
        .collect::<Result<Vec<_>, _>>()
        .map_err(Error::Inline)
}

fn inline_many_fragments(
    inliner: &CssInliner<'_>,
    htmls: &[String],
    css: &str,
) -> Result<Vec<String>, Error> {
    htmls
        .par_iter()
        .map(|html| inliner.inline_fragment(html, css))
        .collect::<Result<Vec<_>, _>>()
        .map_err(Error::Inline)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInline_nativeInlineMany<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    htmls: JObjectArray<'caller, JString<'caller>>,
    cfg: JObject<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let htmls = get_rust_strings(env, &htmls)?;
        let inliner = build_inliner(env, &cfg)?;
        let out = inline_many(&inliner, &htmls)?;
        Ok(new_string_array(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInline_nativeInlineManyFragments<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    htmls: JObjectArray<'caller, JString<'caller>>,
    css: JString<'caller>,
    cfg: JObject<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let htmls = get_rust_strings(env, &htmls)?;
        let css = env.get_rust_string(&css)?;
        let inliner = build_inliner(env, &cfg)?;
        let out = inline_many_fragments(&inliner, &htmls, &css)?;
        Ok(new_string_array(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeNew<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    cfg: JObject<'caller>,
) -> jlong {
    env.with_env(|env| -> Result<jlong, Error> {
        let inliner = build_inliner(env, &cfg)?;
        Ok(Box::into_raw(Box::new(inliner)) as jlong)
    })
    .resolve::<ThrowCssInlineException>()
}

/// # Safety
///
/// `handle` comes from `nativeNew` and is not freed yet; the Java side guarantees both.
unsafe fn inliner_from<'a>(handle: jlong) -> &'a CssInliner<'static> {
    unsafe { &*(handle as *const CssInliner<'static>) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeInline<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    input: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let html = env.get_rust_string(&input)?;
        let inliner = unsafe { inliner_from(handle) };
        let out = inliner.inline(&html)?;
        Ok(JString::from_str(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeInlineFragment<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    input: JString<'caller>,
    css: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let html = env.get_rust_string(&input)?;
        let css = env.get_rust_string(&css)?;
        let inliner = unsafe { inliner_from(handle) };
        let out = inliner.inline_fragment(&html, &css)?;
        Ok(JString::from_str(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeInlineMany<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    htmls: JObjectArray<'caller, JString<'caller>>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let htmls = get_rust_strings(env, &htmls)?;
        let inliner = unsafe { inliner_from(handle) };
        let out = inline_many(inliner, &htmls)?;
        Ok(new_string_array(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeInlineManyFragments<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
    htmls: JObjectArray<'caller, JString<'caller>>,
    css: JString<'caller>,
) -> JObject<'caller> {
    env.with_env(|env| -> Result<JObject, Error> {
        let htmls = get_rust_strings(env, &htmls)?;
        let css = env.get_rust_string(&css)?;
        let inliner = unsafe { inliner_from(handle) };
        let out = inline_many_fragments(inliner, &htmls, &css)?;
        Ok(new_string_array(env, out)?.into())
    })
    .resolve::<ThrowCssInlineException>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_cssinline_CssInliner_nativeFree<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    handle: jlong,
) {
    // SAFETY: `handle` comes from `nativeNew` and the Java side frees it once
    drop(unsafe { Box::from_raw(handle as *mut CssInliner<'static>) });
}
