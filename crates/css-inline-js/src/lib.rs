#[cfg(target_arch = "wasm32")]
use js_sys::Object;
#[cfg(not(target_arch = "wasm32"))]
use napi::{Env, bindgen_prelude::PromiseRaw};
#[cfg(not(target_arch = "wasm32"))]
use napi_derive::napi;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{
    JsCast,
    prelude::{JsValue, wasm_bindgen},
};

mod errors;
mod options;
use options::Options;
#[cfg(not(target_arch = "wasm32"))]
use options::{CheckedOptions, InlinerOptions};

#[cfg(not(target_family = "wasm"))]
#[cfg(not(all(target_os = "linux", target_arch = "arm")))]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline CSS styles from <style> tags to matching elements in the HTML tree and return a string.
pub fn inline(
    html: String,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> Result<String, errors::JsError> {
    let options = options.unwrap_or_default().0;
    inline_inner(html, options)
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline CSS styles into an HTML fragment.
pub fn inline_fragment(
    html: String,
    css: String,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> Result<String, errors::JsError> {
    let options = options.unwrap_or_default().0;
    inline_fragment_inner(html, css, options)
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline CSS styles into the HTML, loading external stylesheets without blocking the event loop.
pub fn inline_async(
    env: &Env,
    html: String,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> napi::Result<PromiseRaw<'_, String>> {
    errors::spawn(env, async move {
        let inliner = css_inline::CssInliner::new(options.unwrap_or_default().0.try_into()?);
        Ok(inliner
            .inline_async(&html)
            .await
            .map_err(errors::InlineError)?)
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline CSS styles into an HTML fragment, loading external stylesheets without blocking the event loop.
pub fn inline_fragment_async(
    env: &Env,
    html: String,
    css: String,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> napi::Result<PromiseRaw<'_, String>> {
    errors::spawn(env, async move {
        let inliner = css_inline::CssInliner::new(options.unwrap_or_default().0.try_into()?);
        Ok(inliner
            .inline_fragment_async(&html, &css)
            .await
            .map_err(errors::InlineError)?)
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(skip_typescript)]
/// Inline CSS styles from <style> tags to matching elements in the HTML tree and return a string.
pub fn inline(html: String, options: JsValue) -> Result<String, errors::JsError> {
    inline_inner(html, parse_options(options)?)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "inlineFragment", skip_typescript)]
/// Inline CSS styles into an HTML fragment.
pub fn inline_fragment(
    html: String,
    css: String,
    options: JsValue,
) -> Result<String, errors::JsError> {
    inline_fragment_inner(html, css, parse_options(options)?)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "inlineAsync", skip_typescript)]
/// Inline CSS styles into the HTML, fetching remote stylesheets without blocking.
pub async fn inline_async(html: String, options: JsValue) -> Result<String, errors::JsError> {
    let inliner = css_inline::CssInliner::new(parse_options(options)?.try_into()?);
    Ok(inliner
        .inline_async(&html)
        .await
        .map_err(errors::InlineError)?)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "inlineFragmentAsync", skip_typescript)]
/// Inline CSS styles into an HTML fragment, fetching remote stylesheets without blocking.
pub async fn inline_fragment_async(
    html: String,
    css: String,
    options: JsValue,
) -> Result<String, errors::JsError> {
    let inliner = css_inline::CssInliner::new(parse_options(options)?.try_into()?);
    Ok(inliner
        .inline_fragment_async(&html, &css)
        .await
        .map_err(errors::InlineError)?)
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline CSS styles into many HTML documents in parallel.
pub fn inline_many(
    htmls: Vec<String>,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> Result<Vec<String>, errors::JsError> {
    let inliner = css_inline::CssInliner::new(options.unwrap_or_default().0.try_into()?);
    inline_many_inner(&inliner, &htmls)
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inline one stylesheet into many HTML fragments in parallel.
pub fn inline_many_fragments(
    htmls: Vec<String>,
    css: String,
    #[napi(ts_arg_type = "InlineOptions | undefined | null")] options: Option<CheckedOptions>,
) -> Result<Vec<String>, errors::JsError> {
    let inliner = css_inline::CssInliner::new(options.unwrap_or_default().0.try_into()?);
    inline_many_fragments_inner(&inliner, &htmls, &css)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "inlineMany", skip_typescript)]
/// Inline CSS styles into many HTML documents.
pub fn inline_many(htmls: Vec<String>, options: JsValue) -> Result<Vec<String>, errors::JsError> {
    let inliner = css_inline::CssInliner::new(parse_options(options)?.try_into()?);
    inline_many_inner(&inliner, &htmls)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = "inlineManyFragments", skip_typescript)]
/// Inline one stylesheet into many HTML fragments.
pub fn inline_many_fragments(
    htmls: Vec<String>,
    css: String,
    options: JsValue,
) -> Result<Vec<String>, errors::JsError> {
    let inliner = css_inline::CssInliner::new(parse_options(options)?.try_into()?);
    inline_many_fragments_inner(&inliner, &htmls, &css)
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
/// Inliner that keeps its options, parsed `extraCss` and stylesheet cache across calls.
pub struct CssInliner {
    inner: std::sync::Arc<css_inline::CssInliner<'static>>,
}

#[cfg(not(target_arch = "wasm32"))]
#[napi]
impl CssInliner {
    #[napi(constructor)]
    pub fn new(
        #[napi(
            ts_arg_type = "(InlineOptions & { /** An LRU cache for external stylesheets. */ cache?: StylesheetCache }) | undefined | null"
        )]
        options: Option<InlinerOptions>,
    ) -> Result<Self, errors::JsError> {
        Ok(CssInliner {
            inner: std::sync::Arc::new(css_inline::CssInliner::new(
                options.unwrap_or_default().try_into()?,
            )),
        })
    }

    #[napi]
    /// Inline CSS styles from <style> tags to matching elements in the HTML tree and return a string.
    pub fn inline(&self, html: String) -> Result<String, errors::JsError> {
        Ok(self.inner.inline(&html).map_err(errors::InlineError)?)
    }

    #[napi]
    /// Inline CSS styles into an HTML fragment.
    pub fn inline_fragment(&self, html: String, css: String) -> Result<String, errors::JsError> {
        Ok(self
            .inner
            .inline_fragment(&html, &css)
            .map_err(errors::InlineError)?)
    }

    #[napi]
    /// Inline CSS styles into the HTML, loading external stylesheets without blocking the event loop.
    pub fn inline_async<'env>(
        &self,
        env: &'env Env,
        html: String,
    ) -> napi::Result<PromiseRaw<'env, String>> {
        let inner = std::sync::Arc::clone(&self.inner);
        errors::spawn(env, async move {
            Ok(inner
                .inline_async(&html)
                .await
                .map_err(errors::InlineError)?)
        })
    }

    #[napi]
    /// Inline CSS styles into an HTML fragment, loading external stylesheets without blocking the event loop.
    pub fn inline_fragment_async<'env>(
        &self,
        env: &'env Env,
        html: String,
        css: String,
    ) -> napi::Result<PromiseRaw<'env, String>> {
        let inner = std::sync::Arc::clone(&self.inner);
        errors::spawn(env, async move {
            Ok(inner
                .inline_fragment_async(&html, &css)
                .await
                .map_err(errors::InlineError)?)
        })
    }

    #[napi]
    /// Inline CSS styles into many HTML documents in parallel.
    pub fn inline_many(&self, htmls: Vec<String>) -> Result<Vec<String>, errors::JsError> {
        inline_many_inner(&self.inner, &htmls)
    }

    #[napi]
    /// Inline one stylesheet into many HTML fragments in parallel.
    pub fn inline_many_fragments(
        &self,
        htmls: Vec<String>,
        css: String,
    ) -> Result<Vec<String>, errors::JsError> {
        inline_many_fragments_inner(&self.inner, &htmls, &css)
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(skip_typescript)]
/// Inliner that keeps its options and parsed `extraCss` across calls.
pub struct CssInliner {
    inner: std::rc::Rc<css_inline::CssInliner<'static>>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl CssInliner {
    #[wasm_bindgen(constructor)]
    pub fn new(options: JsValue) -> Result<CssInliner, errors::JsError> {
        Ok(CssInliner {
            inner: std::rc::Rc::new(css_inline::CssInliner::new(
                parse_options(options)?.try_into()?,
            )),
        })
    }

    /// Inline CSS styles from <style> tags to matching elements in the HTML tree and return a string.
    pub fn inline(&self, html: String) -> Result<String, errors::JsError> {
        Ok(self.inner.inline(&html).map_err(errors::InlineError)?)
    }

    #[wasm_bindgen(js_name = "inlineFragment")]
    /// Inline CSS styles into an HTML fragment.
    pub fn inline_fragment(&self, html: String, css: String) -> Result<String, errors::JsError> {
        Ok(self
            .inner
            .inline_fragment(&html, &css)
            .map_err(errors::InlineError)?)
    }

    #[wasm_bindgen(js_name = "inlineAsync")]
    /// Inline CSS styles into the HTML, fetching remote stylesheets without blocking.
    pub fn inline_async(&self, html: String) -> js_sys::Promise {
        let inner = std::rc::Rc::clone(&self.inner);
        wasm_bindgen_futures::future_to_promise(async move {
            Ok(JsValue::from_str(
                &inner
                    .inline_async(&html)
                    .await
                    .map_err(errors::InlineError)
                    .map_err(errors::JsError::from)?,
            ))
        })
    }

    #[wasm_bindgen(js_name = "inlineFragmentAsync")]
    /// Inline CSS styles into an HTML fragment, fetching remote stylesheets without blocking.
    pub fn inline_fragment_async(&self, html: String, css: String) -> js_sys::Promise {
        let inner = std::rc::Rc::clone(&self.inner);
        wasm_bindgen_futures::future_to_promise(async move {
            Ok(JsValue::from_str(
                &inner
                    .inline_fragment_async(&html, &css)
                    .await
                    .map_err(errors::InlineError)
                    .map_err(errors::JsError::from)?,
            ))
        })
    }

    #[wasm_bindgen(js_name = "inlineMany")]
    /// Inline CSS styles into many HTML documents.
    pub fn inline_many(&self, htmls: Vec<String>) -> Result<Vec<String>, errors::JsError> {
        inline_many_inner(&self.inner, &htmls)
    }

    #[wasm_bindgen(js_name = "inlineManyFragments")]
    /// Inline one stylesheet into many HTML fragments.
    pub fn inline_many_fragments(
        &self,
        htmls: Vec<String>,
        css: String,
    ) -> Result<Vec<String>, errors::JsError> {
        inline_many_fragments_inner(&self.inner, &htmls, &css)
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_options(options: JsValue) -> Result<Options, errors::JsError> {
    if options.is_undefined() {
        Ok(Options::default())
    } else {
        // Struct deserialization reads only the declared fields, so unknown ones are checked here.
        if options.is_object() {
            options::check_option_names(
                Object::keys(options.unchecked_ref::<Object>())
                    .iter()
                    .filter_map(|name| name.as_string()),
            )
            .map_err(|message| errors::generic_failure(&message))?;
        }
        Ok(serde_wasm_bindgen::from_value(options)?)
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip_typescript))]
#[cfg_attr(not(target_arch = "wasm32"), napi)]
/// Get the package version.
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Manually write TypeScript section to provide proper definitions for `InlineOptions`.
#[cfg(target_arch = "wasm32")]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(typescript_custom_section))]
const INLINE: &'static str = r#"export type TagHandling = "keep" | "remove" | "inline";

export type KeepUninlinedCss = "none" | "at_rules" | "used_at_rules" | "all" | "used";

export interface InlineOptions {
    styleTags?: TagHandling,
    linkTags?: TagHandling,
    keepUninlinedCss?: KeepUninlinedCss,
    /** @deprecated Use `styleTags`: `"inline"` for `true`, `"remove"` or `"keep"` for `false`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    inlineStyleTags?: boolean,
    /** @deprecated Use `styleTags: "keep"` without inlining, or `keepUninlinedCss: "all"` with it (`"used"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    keepStyleTags?: boolean,
    /** @deprecated Use `linkTags`: `"keep"` keeps the tag without loading the stylesheet, `"inline"` loads it and removes the tag; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    keepLinkTags?: boolean,
    /** @deprecated Use `keepUninlinedCss: "at_rules"` (`"used_at_rules"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    keepAtRules?: boolean,
    minifyCss?: boolean,
    baseUrl?: string,
    /** @deprecated Use `linkTags`: `"inline"` for `true`, `"remove"` or `"keep"` for `false`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    loadRemoteStylesheets?: boolean,
    extraCss?: string,
    preallocateNodeCapacity?: number,
    /** @deprecated Use `keepUninlinedCss: "all"` (`"used"` with `removeUnusedAtRules`); set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    removeInlinedSelectors?: boolean,
    cssToAttributes?: boolean,
    /** @deprecated Use cssToAttributes */
    applyWidthAttributes?: boolean,
    /** @deprecated Use cssToAttributes */
    applyHeightAttributes?: boolean,
    resolveCssVariables?: boolean,
    mediaType?: string,
    keepClasses?: boolean,
    /** @deprecated Use `keepUninlinedCss: "used_at_rules"` or `"used"`; set both `linkTags` and `keepUninlinedCss`, their defaults change in 1.0 */
    removeUnusedAtRules?: boolean,
    keepIds?: boolean,
    keepImportant?: boolean,
    rewriteUrlsAgainst?: string,
    templateSyntax?: string[],
    templateDelimiters?: [string, string][],
}

export function inline(html: string, options?: InlineOptions): string;
export function inlineFragment(html: string, css: string, options?: InlineOptions): string;
export function inlineAsync(html: string, options?: InlineOptions): Promise<string>;
export function inlineFragmentAsync(html: string, css: string, options?: InlineOptions): Promise<string>;
export function inlineMany(htmls: string[], options?: InlineOptions): string[];
export function inlineManyFragments(htmls: string[], css: string, options?: InlineOptions): string[];
export function version(): string;

export class CssInliner {
    constructor(options?: InlineOptions);
    free(): void;
    inline(html: string): string;
    inlineFragment(html: string, css: string): string;
    inlineAsync(html: string): Promise<string>;
    inlineFragmentAsync(html: string, css: string): Promise<string>;
    inlineMany(htmls: string[]): string[];
    inlineManyFragments(htmls: string[], css: string): string[];
}"#;

fn inline_inner(html: String, options: Options) -> std::result::Result<String, errors::JsError> {
    let inliner = css_inline::CssInliner::new(options.try_into()?);
    Ok(inliner.inline(&html).map_err(errors::InlineError)?)
}

fn inline_fragment_inner(
    html: String,
    css: String,
    options: Options,
) -> std::result::Result<String, errors::JsError> {
    let inliner = css_inline::CssInliner::new(options.try_into()?);
    Ok(inliner
        .inline_fragment(&html, &css)
        .map_err(errors::InlineError)?)
}

// WASM has no threads, so its documents are inlined one after another.
fn inline_many_inner(
    inliner: &css_inline::CssInliner<'_>,
    htmls: &[String],
) -> std::result::Result<Vec<String>, errors::JsError> {
    #[cfg(not(target_arch = "wasm32"))]
    let htmls = htmls.par_iter();
    #[cfg(target_arch = "wasm32")]
    let htmls = htmls.iter();
    Ok(htmls
        .map(|html| inliner.inline(html))
        .collect::<Result<Vec<_>, _>>()
        .map_err(errors::InlineError)?)
}

fn inline_many_fragments_inner(
    inliner: &css_inline::CssInliner<'_>,
    htmls: &[String],
    css: &str,
) -> std::result::Result<Vec<String>, errors::JsError> {
    #[cfg(not(target_arch = "wasm32"))]
    let htmls = htmls.par_iter();
    #[cfg(target_arch = "wasm32")]
    let htmls = htmls.iter();
    Ok(htmls
        .map(|html| inliner.inline_fragment(html, css))
        .collect::<Result<Vec<_>, _>>()
        .map_err(errors::InlineError)?)
}
