#![doc = include_str!("../README.md")]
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
    missing_docs,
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
#![allow(clippy::module_name_repetitions)]
mod error;
mod html;
mod parser;
mod resolver;
mod tags;

pub use error::InlineError;
pub use html::{ParseTemplateSyntaxError, TemplateSyntax};
use html5ever::tendril::StrTendril;
#[cfg(feature = "stylesheet-cache")]
use lru::LruCache;
use selectors::context::SelectorCaches;
use smallvec::SmallVec;
#[cfg(feature = "stylesheet-cache")]
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{
    borrow::Cow,
    fmt::Formatter,
    io::Write,
    iter::Peekable,
    ops::Range,
    sync::{Arc, OnceLock},
};
pub use tags::{KeepUninlinedCss, ParseKeepUninlinedCssError, ParseTagHandlingError, TagHandling};

use html::{
    contains_var, AttributeConversions, CssVariables, Document, InliningMode, NodeData, NodeId,
    Precedence, TemplateDelimiters,
};
use parser::{LayerId, Layers, ParsedStylesheet, Rule, Span};
#[cfg(feature = "async")]
pub use resolver::RetrieveFuture;
pub use resolver::{DefaultStylesheetResolver, StylesheetResolver};
use rustc_hash::FxHashMap;
pub use url::Url;

/// A least-recently-used cache for external stylesheets, keyed by resolved URL.
///
/// Clones share their entries, so inliners built with clones of one cache fetch each stylesheet once.
#[cfg(feature = "stylesheet-cache")]
#[derive(Clone)]
pub struct StylesheetCache {
    entries: Arc<Mutex<LruCache<String, String>>>,
}

#[cfg(feature = "stylesheet-cache")]
impl StylesheetCache {
    /// A cache that holds up to `size` stylesheets.
    #[must_use]
    pub fn new(size: std::num::NonZeroUsize) -> Self {
        StylesheetCache {
            entries: Arc::new(Mutex::new(LruCache::new(size))),
        }
    }

    // No user code runs under the lock, so the cache is consistent even if the lock is poisoned
    fn lock(&self) -> MutexGuard<'_, LruCache<String, String>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(feature = "stylesheet-cache")]
impl std::fmt::Debug for StylesheetCache {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StylesheetCache")
            .field("size", &self.lock().cap())
            .finish()
    }
}

/// Options for [`CssInliner`]. Get the defaults with [`CssInliner::options`].
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone)]
pub struct InlineOptions<'a> {
    /// Remove trailing semicolons and spaces between properties and values.
    minify_css: bool,
    /// Used for loading external stylesheets via relative URLs.
    base_url: Option<Url>,
    /// External stylesheet cache.
    #[cfg(feature = "stylesheet-cache")]
    cache: Option<StylesheetCache>,
    // The point of using `Cow` here is Python bindings, where it is problematic to pass a reference
    // without dealing with memory leaks & unsafe. With `Cow` we can use moved values as `String` in
    // Python wrapper for `CssInliner` and `&str` in Rust & simple functions on the Python side
    /// Additional CSS to inline.
    extra_css: Option<Cow<'a, str>>,
    /// Pre-allocate capacity for HTML nodes during parsing.
    /// It can improve performance when you have an estimate of the number of nodes in your HTML document.
    preallocate_node_capacity: usize,
    /// A way to resolve stylesheets from various sources.
    resolver: Arc<dyn StylesheetResolver>,
    /// Whether `resolver` was set, as the default one is always present.
    custom_resolver: bool,
    /// Add HTML attributes that repeat inlined CSS for email clients that ignore it.
    css_to_attributes: bool,
    /// Substitute `var()` references with the values of the custom properties they refer to
    /// and drop the `--*` declarations from the inlined styles.
    ///
    /// Email clients do not support custom properties; this makes the output work without them.
    resolve_css_variables: bool,
    /// Inline rules from `@media` blocks that apply to this media type, e.g. `print`.
    ///
    /// Queries with media features, such as `(min-width: 600px)`, never apply.
    /// `style` and `link` tags follow the same rule for their `media` attribute, matched against
    /// `screen` when this option is unset.
    media_type: Option<String>,
    /// Keep `class` attributes in the output.
    ///
    /// When disabled, class selectors in kept `<style>` blocks and at-rules match nothing.
    keep_classes: bool,
    /// Keep `id` attributes in the output.
    ///
    /// When disabled, id selectors in kept `<style>` blocks and at-rules match nothing.
    keep_ids: bool,
    /// Keep `!important` in declarations inlined from stylesheets.
    keep_important: bool,
    /// Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes
    /// and in CSS `url()` values to absolute URLs against this base.
    rewrite_urls_against: Option<Url>,
    /// Template syntaxes whose code is kept as written.
    template_syntax: Vec<TemplateSyntax>,
    /// What happens to `<style>` tags.
    style_tags: Option<TagHandling>,
    /// What happens to `<link rel="stylesheet">` tags.
    link_tags: Option<TagHandling>,
    /// Which CSS that was not inlined stays in the output.
    keep_uninlined_css: Option<KeepUninlinedCss>,
}

impl std::fmt::Debug for InlineOptions<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("InlineOptions");
        debug.field("base_url", &self.base_url);
        #[cfg(feature = "stylesheet-cache")]
        {
            debug.field("cache", &self.cache);
        }
        debug
            .field("extra_css", &self.extra_css)
            .field("preallocate_node_capacity", &self.preallocate_node_capacity)
            .field("css_to_attributes", &self.css_to_attributes)
            .field("resolve_css_variables", &self.resolve_css_variables)
            .field("media_type", &self.media_type)
            .field("keep_classes", &self.keep_classes)
            .field("keep_ids", &self.keep_ids)
            .field("keep_important", &self.keep_important)
            .field("rewrite_urls_against", &self.rewrite_urls_against)
            .field("template_syntax", &self.template_syntax)
            .field("style_tags", &self.style_tags)
            .field("link_tags", &self.link_tags)
            .field("keep_uninlined_css", &self.keep_uninlined_css)
            .finish_non_exhaustive()
    }
}

/// Stylesheets that keep the rules that cannot be inlined, such as `:hover`.
#[derive(Debug, Clone, Copy)]
struct KeptRules {
    styles: bool,
    links: bool,
    extra_css: bool,
}

impl KeptRules {
    fn any(self) -> bool {
        self.styles || self.links || self.extra_css
    }
}

#[derive(Debug)]
struct CssChunk {
    range: Range<usize>,
    /// Whether the rules of this chunk that cannot be inlined stay in the output.
    keeps_rules: bool,
    /// The style node this chunk came from, if any.
    /// `None` for linked stylesheets, extra CSS, or fragment CSS.
    style_node: Option<NodeId>,
}

type SelectorList<'i> = SmallVec<[&'i str; 2]>;

#[derive(Debug)]
struct SelectorUsage<'i> {
    selector: &'i str,
    declarations: (usize, usize),
    rule_id: usize,
    chunk_index: usize,
    matched: bool,
}

#[derive(Debug, Default)]
struct RuleRemainder<'i> {
    selectors: SelectorList<'i>,
    declarations: (usize, usize),
    /// Offset of the first selector in the combined CSS.
    offset: usize,
}

#[derive(Debug, Default)]
struct SelectorCleanupState<'i> {
    chunks: Vec<CssChunk>,
    usages: Vec<SelectorUsage<'i>>,
}

impl<'i> SelectorCleanupState<'i> {
    fn record_usage(&mut self, usage: SelectorUsage<'i>) {
        self.usages.push(usage);
    }
}

/// A kept `@layer` block; the range covers its contents.
struct LayerBlock<'i> {
    range: Range<usize>,
    prelude: &'i str,
    layer: LayerId,
    created: bool,
}

/// Renders the `@`-rules and leftover style rules that stay in the output, wrapped in their
/// `@layer` blocks.
struct KeptCss<'a, 'i> {
    source: &'i str,
    layers: &'a Layers<'i>,
    /// Layers whose rules stay in the output, with their ancestors.
    kept: Vec<bool>,
    /// Text of the kept `@`-rules, by their start offset.
    rewritten: FxHashMap<usize, Cow<'i, str>>,
}

impl<'a, 'i> KeptCss<'a, 'i> {
    /// Rules stay in the output as kept `@`-rules or as selector cleanup leftovers.
    fn new(
        source: &'i str,
        layers: &'a Layers<'i>,
        spans: &[Span<'i>],
        rules: &[Rule<'i>],
        cleanup: &SelectorCleanupState<'i>,
        rewritten: FxHashMap<usize, Cow<'i, str>>,
    ) -> Self {
        let mut kept = vec![false; layers.len()];
        let mut mark = |mut id: LayerId| {
            while id != 0 && !kept[id] {
                kept[id] = true;
                id = layers.parent(id);
            }
        };
        for span in spans {
            if let Span::AtRule { range, layer } = span {
                if rewritten
                    .get(&range.start)
                    .is_none_or(|text| !text.is_empty())
                {
                    mark(*layer);
                }
            }
        }
        for usage in cleanup.usages.iter().filter(|usage| !usage.matched) {
            mark(rules[usage.rule_id].layer);
        }
        KeptCss {
            source,
            layers,
            kept,
            rewritten,
        }
    }

    /// Whether `layer` or an ancestor has rules in the output, so its position matters.
    fn is_kept(&self, mut layer: LayerId) -> bool {
        while layer != 0 {
            if self.kept[layer] {
                return true;
            }
            layer = self.layers.parent(layer);
        }
        false
    }

    /// Render the spans within `range` of the source together with `items` (offset, text),
    /// one per line within `@layer` blocks.
    fn render(
        &self,
        spans: &[Span<'i>],
        range: &Range<usize>,
        mut items: Vec<(usize, Cow<'i, str>)>,
    ) -> Vec<Cow<'i, str>> {
        let mut blocks = Vec::new();
        for span in spans.iter().filter(|span| range.contains(&span.start())) {
            match span {
                // An unterminated `@`-rule runs into the following blocks; it ends with its own.
                Span::AtRule { range: at_rule, .. } => items.push((
                    at_rule.start,
                    match self.rewritten.get(&at_rule.start) {
                        Some(text) if at_rule.end <= range.end => text.clone(),
                        _ => Cow::Borrowed(
                            self.source[at_rule.start..at_rule.end.min(range.end)].trim(),
                        ),
                    },
                )),
                Span::LayerStatement {
                    start,
                    prelude,
                    layers,
                } => {
                    if layers.iter().any(|&layer| self.is_kept(layer)) {
                        items.push((*start, Cow::Owned(format!("@layer {};", prelude.trim()))));
                    }
                }
                Span::LayerBlock {
                    range: block,
                    prelude,
                    layer,
                    created,
                } => blocks.push(LayerBlock {
                    range: block.start..block.end.min(range.end),
                    prelude,
                    layer: *layer,
                    created: *created,
                }),
            }
        }
        items.retain(|(_, text)| !text.is_empty());
        items.sort_by_key(|(offset, _)| *offset);
        blocks.sort_by_key(|block| block.range.start);
        self.render_tree(&mut items.into_iter().peekable(), &blocks, range.end)
    }

    /// Blocks are sorted by start and nest, so the blocks starting inside one are its children.
    #[allow(clippy::arithmetic_side_effects)]
    fn render_tree(
        &self,
        items: &mut Peekable<std::vec::IntoIter<(usize, Cow<'i, str>)>>,
        blocks: &[LayerBlock<'i>],
        end: usize,
    ) -> Vec<Cow<'i, str>> {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(block) = blocks.get(i) {
            while let Some((_, text)) = items.next_if(|(offset, _)| *offset < block.range.start) {
                out.push(text);
            }
            let mut j = i + 1;
            while blocks
                .get(j)
                .is_some_and(|child| child.range.start < block.range.end)
            {
                j += 1;
            }
            let inner = self.render_tree(items, &blocks[i + 1..j], block.range.end);
            let prelude = block.prelude.trim();
            if inner.is_empty() {
                // The block declared the layer; a statement keeps its position.
                if block.created && !prelude.is_empty() && self.is_kept(block.layer) {
                    out.push(Cow::Owned(format!("@layer {prelude};")));
                }
            } else {
                let is_open = inner
                    .last()
                    .is_some_and(|rule| parser::runs_into_what_follows(rule));
                let inner = inner.join("\n");
                let mut text = if prelude.is_empty() {
                    format!("@layer {{\n{inner}")
                } else {
                    format!("@layer {prelude} {{\n{inner}")
                };
                // A rule left open by the end of the stylesheet would take in the closing brace
                if !is_open {
                    text.push_str("\n}");
                }
                out.push(Cow::Owned(text));
            }
            i = j;
        }
        while let Some((_, text)) = items.next_if(|(offset, _)| *offset < end) {
            out.push(text);
        }
        out
    }
}

/// Whether `selector` without its dynamic pseudo-classes and pseudo-elements matches no element.
/// `false` when that cannot be decided.
fn matches_nothing(document: &Document<'_>, selector: &str, caches: &mut SelectorCaches) -> bool {
    parser::without_dynamic_pseudos(selector).is_some_and(|selector| {
        document
            .select(&selector, caches)
            .is_ok_and(|mut matching| matching.next().is_none())
    })
}

/// Find which chunk contains the given byte offset.
fn find_chunk_index(chunks: &[CssChunk], offset: usize) -> Option<usize> {
    chunks
        .iter()
        .position(|chunk| chunk.range.contains(&offset))
}

/// Compute chunk indices for all rules based on where their selectors point in the source.
#[allow(clippy::arithmetic_side_effects)]
fn compute_rule_chunk_indices(
    rules: &[Rule<'_>],
    source: &str,
    chunks: &[CssChunk],
) -> Vec<Option<usize>> {
    let source_start = source.as_ptr() as usize;
    let source_end = source_start.saturating_add(source.len());

    rules
        .iter()
        .map(|rule| {
            let sel_start = rule.selectors.as_ptr() as usize;
            // Check if selectors slice is within source bounds
            if sel_start >= source_start && sel_start < source_end {
                let offset = sel_start.wrapping_sub(source_start);
                find_chunk_index(chunks, offset)
            } else {
                None
            }
        })
        .collect()
}

struct CssBuffer {
    raw: String,
    chunks: Option<Vec<CssChunk>>,
    /// Where each stylesheet ends in `raw`. Each is parsed on its own, so an unclosed block,
    /// string, or comment ends with its stylesheet instead of swallowing the next one.
    ends: Vec<usize>,
}

impl CssBuffer {
    fn new(track_chunks: bool) -> Self {
        CssBuffer {
            raw: String::new(),
            chunks: track_chunks.then(Vec::new),
            ends: Vec::new(),
        }
    }

    fn push(
        &mut self,
        style_node: Option<NodeId>,
        keeps_rules: bool,
        content: &str,
        append_newline: bool,
    ) {
        if content.is_empty() {
            return;
        }
        let start = self.raw.len();
        self.raw.push_str(content);
        // The separator is not part of the stylesheet: a newline would end a string open at its end
        self.ends.push(self.raw.len());
        if append_newline {
            self.raw.push('\n');
        }
        let end = self.raw.len();
        if let Some(chunks) = &mut self.chunks {
            chunks.push(CssChunk {
                range: start..end,
                keeps_rules,
                style_node,
            });
        }
    }

    fn into_parts(self) -> (String, Option<Vec<CssChunk>>, Vec<usize>) {
        (self.raw, self.chunks, self.ends)
    }
}

/// Style rules that were not inlined, rendered per chunk and keyed by their offset in the
/// combined CSS.
fn rule_leftovers<'i>(
    state: &SelectorCleanupState<'i>,
    source: &'i str,
    declarations: &[parser::Declaration<'i>],
) -> Vec<Vec<(usize, Cow<'i, str>)>> {
    let source_start = source.as_ptr() as usize;
    let mut chunk_remainders: Vec<Vec<RuleRemainder<'i>>> =
        (0..state.chunks.len()).map(|_| Vec::new()).collect();
    let mut remainder_lookup: FxHashMap<(usize, usize), usize> = FxHashMap::default();

    for usage in &state.usages {
        if usage.matched {
            continue;
        }
        let trimmed = usage.selector.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = (usage.chunk_index, usage.rule_id);
        let entry_index = remainder_lookup.entry(key).or_insert_with(|| {
            let idx = chunk_remainders[usage.chunk_index].len();
            chunk_remainders[usage.chunk_index].push(RuleRemainder {
                selectors: SelectorList::new(),
                declarations: usage.declarations,
                offset: (trimmed.as_ptr() as usize).wrapping_sub(source_start),
            });
            idx
        });
        chunk_remainders[usage.chunk_index][*entry_index]
            .selectors
            .push(trimmed);
    }
    chunk_remainders
        .iter()
        .map(|remainders| {
            remainders
                .iter()
                .map(|remainder| {
                    let mut text = String::new();
                    append_rule(&mut text, remainder, declarations);
                    (remainder.offset, Cow::Owned(text))
                })
                .collect()
        })
        .collect()
}

/// Leftovers of the stylesheets without a `<style>` tag of their own, in application order, with
/// `@import` rules and the `@layer` statements before them first.
fn head_leftovers<'i>(
    state: &SelectorCleanupState<'i>,
    leftovers: &mut [Vec<(usize, Cow<'i, str>)>],
    kept: &KeptCss<'_, 'i>,
    spans: &[Span<'i>],
) -> Option<String> {
    let mut imports = Vec::new();
    let mut rest = Vec::new();
    for (chunk, items) in state.chunks.iter().zip(leftovers) {
        if chunk.style_node.is_some() || !chunk.keeps_rules {
            continue;
        }
        let rules = kept.render(spans, &chunk.range, std::mem::take(items));
        let last_import = rules.iter().rposition(|rule| parser::is_import(rule));
        for (index, rule) in rules.into_iter().enumerate() {
            if parser::is_import(&rule)
                || (last_import.is_some_and(|last| index < last)
                    && parser::is_layer_statement(&rule))
            {
                imports.push(rule);
            } else {
                rest.push(rule);
            }
        }
    }
    imports.append(&mut rest);
    (!imports.is_empty()).then(|| imports.join("\n"))
}

/// Keep `<style>` tags with template code between their rules as written: the code may wrap
/// rules that are inlined, and rewriting the tag would separate them.
fn keep_style_tags_with_template_code(
    state: &SelectorCleanupState<'_>,
    document: &mut Document<'_>,
    delimiters: &TemplateDelimiters,
    source: &str,
    declarations: &[parser::Declaration<'_>],
    spans: &[Span<'_>],
) {
    let source_start = source.as_ptr() as usize;
    for chunk in &state.chunks {
        let Some(node_id) = chunk.style_node.filter(|_| chunk.keeps_rules) else {
            continue;
        };
        let blocks = delimiters.blocks_in(&source[chunk.range.clone()]);
        if blocks.is_empty() {
            continue;
        }
        // Code inside a declaration value or a kept `@`-rule stays with it. A block holding
        // one is CSS read as template code, as with `{` `}` delimiters.
        let covered: Vec<Range<usize>> = declarations
            .iter()
            .map(|(_, value)| {
                let start = (value.as_ptr() as usize).wrapping_sub(source_start);
                start..start.saturating_add(value.len())
            })
            .chain(spans.iter().filter_map(|span| match span {
                Span::AtRule { range, .. } => Some(range.clone()),
                _ => None,
            }))
            .filter(|range| chunk.range.contains(&range.start))
            .collect();
        let between_rules = blocks.iter().any(|block| {
            let start = chunk.range.start.saturating_add(block.start);
            let end = chunk.range.start.saturating_add(block.end);
            !covered
                .iter()
                .any(|range| range.start < end && start < range.end)
        });
        if between_rules {
            document.keep_stylesheet(node_id);
        }
    }
}

/// Rewrite the `<style>` blocks to what remains after inlining.
fn apply_selector_cleanup<'i>(
    state: &SelectorCleanupState<'i>,
    leftovers: Vec<Vec<(usize, Cow<'i, str>)>>,
    document: &mut Document<'_>,
    kept: &KeptCss<'_, 'i>,
    spans: &[Span<'i>],
) {
    for (chunk, items) in state.chunks.iter().zip(leftovers) {
        let Some(node_id) = chunk.style_node.filter(|_| chunk.keeps_rules) else {
            continue;
        };
        if document.is_marked_keep(node_id) || document.is_kept_stylesheet(node_id) {
            continue;
        }
        let rules = kept.render(spans, &chunk.range, items);
        if rules.is_empty() && !document.has_uncollected_css(node_id) {
            document.detach_node(node_id);
            continue;
        }
        overwrite_style_node(document, node_id, &rules);
        document.keep_stylesheet(node_id);
    }
}

fn append_rule<'i>(
    buffer: &mut String,
    remainder: &RuleRemainder<'i>,
    declarations: &[parser::Declaration<'i>],
) {
    let (start, end) = remainder.declarations;
    if start >= end || end > declarations.len() {
        return;
    }
    let declarations = &declarations[start..end];
    // `selector, ` per selector, ` name: value;` per declaration and the braces.
    let size = remainder
        .selectors
        .iter()
        .map(|selector| selector.len().saturating_add(2))
        .chain(
            declarations
                .iter()
                .map(|(name, value)| name.len().saturating_add(value.len()).saturating_add(4)),
        )
        .fold(2, usize::saturating_add);
    buffer.reserve(size);
    let mut selectors_iter = remainder.selectors.iter().peekable();
    while let Some(selector) = selectors_iter.next() {
        buffer.push_str(selector);
        if selectors_iter.peek().is_some() {
            buffer.push_str(", ");
        }
    }
    buffer.push_str(" {");
    for (name, value) in declarations {
        buffer.push(' ');
        buffer.push_str(name);
        buffer.push(':');
        buffer.push(' ');
        let value = value.trim_start();
        let mut written = value.trim_end();
        if parser::runs_into_what_follows(written) {
            if parser::runs_into_what_follows(value) {
                // Left open by the end of the stylesheet: a `;` or `}` would become part of it
                buffer.push_str(written);
                return;
            }
            // The newline ends an invalid string
            written = value;
        }
        buffer.push_str(written);
        if !written.ends_with(';') {
            buffer.push(';');
        }
    }
    buffer.push_str(" }");
}

/// Replace the text of a `<style>` node with `rules` joined by newlines.
fn overwrite_style_node(document: &mut Document<'_>, node_id: NodeId, rules: &[Cow<'_, str>]) {
    // A style with template code inside `<svg>` stays as written
    let mut child = document[node_id].first_child;
    while let Some(id) = child {
        if matches!(document[id].data, NodeData::Template { .. }) {
            return;
        }
        child = document[id].next_sibling;
    }
    if let Some(text_node_id) = document[node_id].first_child {
        if let NodeData::Text { text } = &mut document[text_node_id].data {
            let size = rules
                .iter()
                .map(|rule| rule.len().saturating_add(1))
                .fold(0, usize::saturating_add);
            let mut joined = StrTendril::with_capacity(u32::try_from(size).unwrap_or(u32::MAX));
            for (idx, rule) in rules.iter().enumerate() {
                // Every rendered rule is non-empty and trimmed, so the joined text needs no trim.
                debug_assert!(!rule.is_empty() && rule.trim().len() == rule.len());
                if idx != 0 {
                    joined.push_char('\n');
                }
                joined.push_slice(rule);
            }
            *text = html::Text::Owned(joined);
        }
    }
}

mod sealed {
    pub trait Sealed {}
}

/// A string option value: a string, or `None` to unset the option.
///
/// Pass an `Option<String>` as `Option<Cow<str>>`:
///
/// ```rust
/// use std::borrow::Cow;
///
/// let extra_css: Option<String> = Some("h1 { color: blue; }".to_string());
/// let inliner = css_inline::CssInliner::options()
///     .extra_css(extra_css.map(Cow::Owned))
///     .build();
/// ```
pub trait OptionalString<'a>: sealed::Sealed {
    /// Convert into the option value.
    fn into_option(self) -> Option<Cow<'a, str>>;
}

impl sealed::Sealed for &str {}
impl<'a> OptionalString<'a> for &'a str {
    fn into_option(self) -> Option<Cow<'a, str>> {
        Some(Cow::Borrowed(self))
    }
}

impl sealed::Sealed for &String {}
impl<'a> OptionalString<'a> for &'a String {
    fn into_option(self) -> Option<Cow<'a, str>> {
        Some(Cow::Borrowed(self.as_str()))
    }
}

impl sealed::Sealed for String {}
impl<'a> OptionalString<'a> for String {
    fn into_option(self) -> Option<Cow<'a, str>> {
        Some(Cow::Owned(self))
    }
}

impl sealed::Sealed for Cow<'_, str> {}
impl<'a> OptionalString<'a> for Cow<'a, str> {
    fn into_option(self) -> Option<Cow<'a, str>> {
        Some(self)
    }
}

impl sealed::Sealed for Option<Cow<'_, str>> {}
impl<'a> OptionalString<'a> for Option<Cow<'a, str>> {
    fn into_option(self) -> Option<Cow<'a, str>> {
        self
    }
}

impl<'a> InlineOptions<'a> {
    /// Remove trailing semicolons and spaces between properties and values.
    #[must_use]
    pub fn minify_css(mut self, minify_css: bool) -> Self {
        self.minify_css = minify_css;
        self
    }

    /// Base URL for relative stylesheet `link` hrefs. Used only with
    /// [`TagHandling::Inline`] link tags; otherwise inlining returns
    /// [`InlineError::UnusedLoadingOptions`].
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<Option<Url>>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Cache for external stylesheets. Used only with [`TagHandling::Inline`] link tags; otherwise
    /// inlining returns [`InlineError::UnusedLoadingOptions`].
    #[must_use]
    #[cfg(feature = "stylesheet-cache")]
    pub fn cache(mut self, cache: impl Into<Option<StylesheetCache>>) -> Self {
        self.cache = cache.into();
        self
    }

    /// Extra CSS to inline. See [`OptionalString`] for the accepted types.
    #[must_use]
    pub fn extra_css(mut self, extra_css: impl OptionalString<'a>) -> Self {
        self.extra_css = extra_css.into_option();
        self
    }

    /// Number of HTML nodes to preallocate during parsing. Set it to the expected node count to
    /// avoid reallocations.
    #[must_use]
    pub fn preallocate_node_capacity(mut self, preallocate_node_capacity: usize) -> Self {
        self.preallocate_node_capacity = preallocate_node_capacity;
        self
    }

    /// Resolver that loads external stylesheets. Used only with [`TagHandling::Inline`] link tags;
    /// otherwise inlining returns [`InlineError::UnusedLoadingOptions`].
    #[must_use]
    pub fn resolver(mut self, resolver: Arc<dyn StylesheetResolver>) -> Self {
        self.resolver = resolver;
        self.custom_resolver = true;
        self
    }

    /// Add HTML attributes that repeat inlined CSS for email clients that ignore it, such as
    /// classic Outlook:
    ///
    /// - `width` and `height` on `table`, `td`, `th` and `img`;
    /// - `bgcolor` from `background-color` on `table`, `tr`, `td` and `th`;
    /// - `align` from `text-align` on `tr`, `td`, `th`, `p` and `div`, and from `float` or
    ///   `margin: 0 auto` on `table` and `img`;
    /// - `valign` from `vertical-align` on `tr`, `td` and `th`;
    /// - `cellspacing` from `border-spacing` on `table`;
    /// - `border="0"` from `border: none` on `table` and `img`.
    ///
    /// Attributes already on an element are kept.
    #[must_use]
    pub fn css_to_attributes(mut self, enabled: bool) -> Self {
        self.css_to_attributes = enabled;
        self
    }

    /// Replace `var()` references with the values of the custom properties they refer to and drop
    /// the `--*` declarations from the inlined styles. Email clients do not support custom
    /// properties.
    #[must_use]
    pub fn resolve_css_variables(mut self, resolve: bool) -> Self {
        self.resolve_css_variables = resolve;
        self
    }

    /// Inline rules from `@media` blocks that apply to the given media type, e.g. `print`.
    ///
    /// Queries with media features, such as `(min-width: 600px)`, never apply.
    /// `style` and `link` tags follow the same rule for their `media` attribute, matched against
    /// `screen` when this option is unset.
    #[must_use]
    pub fn media_type<'b>(mut self, media_type: impl OptionalString<'b>) -> Self {
        self.media_type = media_type.into_option().map(Cow::into_owned);
        self
    }

    /// Keep `class` attributes in the output.
    ///
    /// When disabled, class selectors in kept `<style>` blocks and at-rules match nothing.
    #[must_use]
    pub fn keep_classes(mut self, enabled: bool) -> Self {
        self.keep_classes = enabled;
        self
    }

    /// Keep `id` attributes in the output.
    ///
    /// When disabled, id selectors in kept `<style>` blocks and at-rules match nothing.
    #[must_use]
    pub fn keep_ids(mut self, enabled: bool) -> Self {
        self.keep_ids = enabled;
        self
    }

    /// Keep `!important` in declarations inlined from stylesheets.
    #[must_use]
    pub fn keep_important(mut self, enabled: bool) -> Self {
        self.keep_important = enabled;
        self
    }

    /// Rewrite relative URLs in `href`, `src`, `srcset`, `poster` and `background` attributes
    /// and in CSS `url()` values to absolute URLs against this base.
    ///
    /// A base that cannot hold relative URLs, such as `mailto:` or `data:`, rewrites nothing.
    #[must_use]
    pub fn rewrite_urls_against(mut self, rewrite_urls_against: impl Into<Option<Url>>) -> Self {
        self.rewrite_urls_against = rewrite_urls_against.into();
        self
    }

    /// Keep template code in these syntaxes as written, for HTML that a template engine renders
    /// after inlining.
    ///
    /// The HTML parser moves text out of tables and reads `<` as the start of a tag, so a loop
    /// around table rows or a condition such as `<% if a < b %>` breaks without this. Template
    /// code between attributes, as in `<td {% if wide %}width="100"{% endif %}>`, is kept too,
    /// along with the attributes between its blocks. Attributes kept this way, or written next to
    /// template code without whitespace, are not used to match selectors.
    ///
    /// ```rust
    /// use css_inline::{CssInliner, TemplateSyntax};
    /// let inliner = CssInliner::options()
    ///     .template_syntax([TemplateSyntax::Jinja, TemplateSyntax::custom("[[", "]]")])
    ///     .build();
    /// ```
    #[must_use]
    pub fn template_syntax(mut self, syntax: impl IntoIterator<Item = TemplateSyntax>) -> Self {
        self.template_syntax = syntax.into_iter().collect();
        self
    }

    /// What happens to `<style>` tags and their CSS. Default: [`TagHandling::Inline`].
    #[must_use]
    pub fn style_tags(mut self, handling: TagHandling) -> Self {
        self.style_tags = Some(handling);
        self
    }

    /// What happens to `<link rel="stylesheet">` tags and their CSS. Default:
    /// [`TagHandling::Keep`].
    ///
    /// Inlining loads the stylesheets over the network or from local files; a `link` tag can
    /// point to any URL the process can reach or any file it can read, so use
    /// [`TagHandling::Keep`] or [`TagHandling::Remove`] for untrusted HTML.
    #[must_use]
    pub fn link_tags(mut self, handling: TagHandling) -> Self {
        self.link_tags = Some(handling);
        self
    }

    /// Which CSS that was not inlined stays in the output. Inlined `<style>` tags keep theirs in
    /// place and are removed when nothing is left. Inlined `<link>` tags and `extra_css` keep
    /// theirs in a new `<style>` at the end of `<head>`, which fragments do not get. Tags kept as
    /// written are not changed. Default: [`KeepUninlinedCss::AtRules`].
    #[must_use]
    pub fn keep_uninlined_css(mut self, kept: KeepUninlinedCss) -> Self {
        self.keep_uninlined_css = Some(kept);
        self
    }

    /// Build a [`CssInliner`] with these options.
    #[must_use]
    pub fn build(self) -> CssInliner<'a> {
        CssInliner::new(self)
    }
}

impl Default for InlineOptions<'_> {
    #[inline]
    fn default() -> Self {
        InlineOptions {
            minify_css: false,
            base_url: None,
            #[cfg(feature = "stylesheet-cache")]
            cache: None,
            extra_css: None,
            preallocate_node_capacity: 32,
            resolver: Arc::new(DefaultStylesheetResolver::new()),
            custom_resolver: false,
            css_to_attributes: false,
            resolve_css_variables: false,
            media_type: None,
            keep_classes: true,
            keep_ids: true,
            keep_important: true,
            rewrite_urls_against: None,
            template_syntax: Vec::new(),
            style_tags: None,
            link_tags: None,
            keep_uninlined_css: None,
        }
    }
}

/// `Result` with [`InlineError`] as the error type.
pub type Result<T> = std::result::Result<T, InlineError>;

/// Option values inlining runs with, unset options resolved to their defaults.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy)]
struct Settings {
    inline_style_tags: bool,
    keep_style_tags: bool,
    keep_link_tags: bool,
    load_remote_stylesheets: bool,
    keep_uninlined_css: KeepUninlinedCss,
}

/// CSS inliner. Build it once with [`CssInliner::options`] and reuse it across calls and threads.
///
/// `'a` is the lifetime of borrowed string options such as `extra_css`. Pass owned strings for a
/// `CssInliner<'static>`.
pub struct CssInliner<'a> {
    options: InlineOptions<'a>,
    settings: Settings,
    kept_rules: KeptRules,
    /// `extra_css`, parsed on first use.
    extra_css: OnceLock<ParsedStylesheet>,
    template_delimiters: Option<TemplateDelimiters>,
    /// Options that load stylesheets, set while `link_tags` does not load them.
    unused_loading_options: Vec<&'static str>,
}

impl std::fmt::Debug for CssInliner<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CssInliner")
            .field("options", &self.options)
            .finish()
    }
}

const GROWTH_COEFFICIENT: f64 = 1.5;
// A rough coefficient to calculate the number of individual declarations based on the total CSS size.
// Stylesheets average 40-80 bytes per declaration.
const DECLARATION_SIZE_COEFFICIENT: f64 = 60.0;

/// Unused capacity, in bytes, below which a list kept until serialization is not shrunk:
/// the copy costs more than the memory it frees.
const SHRINK_THRESHOLD: usize = 4096;

/// Free the unused capacity of a list that lives until serialization, if it is large.
pub(crate) fn shrink_unused_capacity<T>(list: &mut Vec<T>) {
    let unused = list.capacity().saturating_sub(list.len());
    if unused.saturating_mul(size_of::<T>()) >= SHRINK_THRESHOLD {
        list.shrink_to_fit();
    }
}

fn allocate_output_buffer(html: &str) -> Vec<u8> {
    // Allocating more memory than the input HTML, as the inlined version is usually bigger
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation
    )]
    Vec::with_capacity(
        (html.len() as f64 * GROWTH_COEFFICIENT)
            .min(usize::MAX as f64)
            .round() as usize,
    )
}

/// Reuse the output buffer instead of copying it into a new `String`.
fn into_string(out: Vec<u8>) -> String {
    String::from_utf8(out)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

impl<'a> CssInliner<'a> {
    /// Create an inliner with `options`.
    #[must_use]
    #[inline]
    pub fn new(options: InlineOptions<'a>) -> Self {
        let style_tags = options.style_tags.unwrap_or(TagHandling::Inline);
        let link_tags = options.link_tags.unwrap_or(TagHandling::Keep);
        let keep_uninlined_css = options
            .keep_uninlined_css
            .unwrap_or(KeepUninlinedCss::AtRules);
        let keeps = keep_uninlined_css != KeepUninlinedCss::None;
        let mut unused_loading_options = Vec::new();
        if link_tags != TagHandling::Inline {
            if options.base_url.is_some() {
                unused_loading_options.push("base_url");
            }
            if options.custom_resolver {
                unused_loading_options.push("resolver");
            }
            #[cfg(feature = "stylesheet-cache")]
            if options.cache.is_some() {
                unused_loading_options.push("cache");
            }
        }
        CssInliner {
            template_delimiters: TemplateDelimiters::new(&options.template_syntax),
            options,
            settings: Settings {
                inline_style_tags: style_tags == TagHandling::Inline,
                keep_style_tags: style_tags == TagHandling::Keep,
                keep_link_tags: link_tags == TagHandling::Keep,
                load_remote_stylesheets: link_tags == TagHandling::Inline,
                keep_uninlined_css,
            },
            kept_rules: KeptRules {
                styles: keeps && style_tags == TagHandling::Inline,
                links: keeps && link_tags == TagHandling::Inline,
                extra_css: keeps,
            },
            extra_css: OnceLock::new(),
            unused_loading_options,
        }
    }

    /// Default options. Change them and call [`InlineOptions::build`].
    ///
    /// # Examples
    ///
    /// Load linked stylesheets with relative hrefs:
    ///
    /// ```rust
    /// use css_inline::{CssInliner, TagHandling, Url};
    /// # fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let url = Url::parse("https://api.example.com")?;
    /// let inliner = CssInliner::options()
    ///     .link_tags(TagHandling::Inline)
    ///     .base_url(url)
    ///     .build();
    /// # Ok(())
    /// # }
    /// # run().unwrap();
    /// ```
    #[must_use]
    #[inline]
    pub fn options() -> InlineOptions<'a> {
        InlineOptions::default()
    }

    /// Inline CSS from `style` and `link` tags and `extra_css` into `html` and return a complete
    /// HTML document.
    ///
    /// # Errors
    ///
    /// Returns an error if an option that loads stylesheets is set without
    /// [`TagHandling::Inline`] link tags, or a stylesheet fails to load.
    #[inline]
    pub fn inline(&self, html: &str) -> Result<String> {
        let mut out = allocate_output_buffer(html);
        self.inline_to(html, &mut out)?;
        Ok(into_string(out))
    }

    /// Inline CSS into `html` and write the document to `target`, e.g. a file.
    ///
    /// # Errors
    ///
    /// Returns an error if an option that loads stylesheets is set without
    /// [`TagHandling::Inline`] link tags, a stylesheet fails to load or writing to `target` fails.
    #[inline]
    pub fn inline_to<W: Write>(&self, html: &str, target: &mut W) -> Result<()> {
        self.check_options()?;
        self.inline_to_impl(html, None, target, InliningMode::Document, &|url| {
            self.options.resolver.retrieve(url)
        })
    }

    /// Inline `css` and the CSS from `style` and `link` tags into the HTML fragment `html`.
    ///
    /// The output stays a fragment: it gets no `<html>`, `<head>` or `<body>` tags, and of those
    /// in the input, only their contents remain. Use [`inline`](CssInliner::inline) for full
    /// documents.
    ///
    /// # Errors
    ///
    /// Returns an error if an option that loads stylesheets is set without
    /// [`TagHandling::Inline`] link tags, or a stylesheet fails to load.
    pub fn inline_fragment(&self, html: &str, css: &str) -> Result<String> {
        let mut out = allocate_output_buffer(html);
        self.inline_fragment_to(html, css, &mut out)?;
        Ok(into_string(out))
    }

    /// Inline CSS into an HTML fragment and write the result to `target`. See
    /// [`inline_fragment`](CssInliner::inline_fragment).
    ///
    /// # Errors
    ///
    /// Returns an error if an option that loads stylesheets is set without
    /// [`TagHandling::Inline`] link tags, a stylesheet fails to load or writing to `target` fails.
    pub fn inline_fragment_to<W: Write>(
        &self,
        html: &str,
        css: &str,
        target: &mut W,
    ) -> Result<()> {
        self.check_options()?;
        self.inline_to_impl(html, Some(css), target, InliningMode::Fragment, &|url| {
            self.options.resolver.retrieve(url)
        })
    }

    fn check_options(&self) -> Result<()> {
        if !self.unused_loading_options.is_empty() {
            return Err(InlineError::UnusedLoadingOptions {
                options: self.unused_loading_options.clone(),
            });
        }
        Ok(())
    }

    /// Non-blocking version of [`CssInliner::inline`]. Fetches external stylesheets concurrently
    /// with [`StylesheetResolver::retrieve_async`].
    ///
    /// # Errors
    ///
    /// Same as [`CssInliner::inline`].
    #[cfg(feature = "async")]
    pub async fn inline_async(&self, html: &str) -> Result<String> {
        let mut out = allocate_output_buffer(html);
        self.inline_to_async(html, &mut out).await?;
        Ok(into_string(out))
    }

    /// Non-blocking version of [`CssInliner::inline_to`].
    ///
    /// # Errors
    ///
    /// Same as [`CssInliner::inline_to`].
    #[cfg(feature = "async")]
    pub async fn inline_to_async<W: Write>(&self, html: &str, target: &mut W) -> Result<()> {
        self.check_options()?;
        let stylesheets = self.fetch_stylesheets(html, InliningMode::Document).await?;
        self.inline_to_impl(html, None, target, InliningMode::Document, &|url| {
            // `fetch_stylesheets` collects the same URLs from the same HTML
            Ok(stylesheets[url].clone())
        })
    }

    /// Non-blocking version of [`CssInliner::inline_fragment`].
    ///
    /// # Errors
    ///
    /// Same as [`CssInliner::inline_fragment`].
    #[cfg(feature = "async")]
    pub async fn inline_fragment_async(&self, html: &str, css: &str) -> Result<String> {
        let mut out = allocate_output_buffer(html);
        self.inline_fragment_to_async(html, css, &mut out).await?;
        Ok(into_string(out))
    }

    /// Non-blocking version of [`CssInliner::inline_fragment_to`].
    ///
    /// # Errors
    ///
    /// Same as [`CssInliner::inline_fragment_to`].
    #[cfg(feature = "async")]
    pub async fn inline_fragment_to_async<W: Write>(
        &self,
        html: &str,
        css: &str,
        target: &mut W,
    ) -> Result<()> {
        self.check_options()?;
        let stylesheets = self.fetch_stylesheets(html, InliningMode::Fragment).await?;
        self.inline_to_impl(html, Some(css), target, InliningMode::Fragment, &|url| {
            // `fetch_stylesheets` collects the same URLs from the same HTML
            Ok(stylesheets[url].clone())
        })
    }

    #[cfg(feature = "async")]
    async fn fetch_stylesheets(
        &self,
        html: &str,
        mode: InliningMode,
    ) -> Result<FxHashMap<String, String>> {
        let mut stylesheets = FxHashMap::default();
        if !self.settings.load_remote_stylesheets {
            return Ok(stylesheets);
        }
        let mut missing = Vec::new();
        {
            // Dropped before any `.await`, as `Document` is not `Send`
            let mut document = Document::parse_with_templates(
                html,
                self.options.preallocate_node_capacity,
                mode,
                self.template_delimiters.as_ref(),
            );
            self.skip_other_media(&mut document, false, false);
            let mut urls = document
                .stylesheets()
                .map(|href| self.get_full_url(href).into_owned())
                .collect::<Vec<_>>();
            urls.sort_unstable();
            urls.dedup();
            for url in urls {
                // Copied, so an eviction before `inline_to_impl` reads the cache does not lose it
                #[cfg(feature = "stylesheet-cache")]
                if let Some(cache) = self.options.cache.as_ref() {
                    let mut cache = cache.lock();
                    if let Some(css) = cache.get(&url) {
                        stylesheets.insert(url, css.clone());
                        continue;
                    }
                }
                missing.push(url);
            }
        }
        let fetched = futures_util::future::try_join_all(
            missing
                .iter()
                .map(|url| self.options.resolver.retrieve_async(url)),
        )
        .await?;
        stylesheets.extend(missing.into_iter().zip(fetched));
        Ok(stylesheets)
    }

    #[allow(clippy::too_many_lines)]
    fn inline_to_impl<W: Write>(
        &self,
        html: &str,
        css: Option<&str>,
        target: &mut W,
        mode: InliningMode,
        retrieve: &dyn Fn(&str) -> Result<String>,
    ) -> Result<()> {
        let mut document = Document::parse_with_templates(
            html,
            self.options.preallocate_node_capacity,
            mode,
            self.template_delimiters.as_ref(),
        );
        let track_selector_cleanup = self.kept_rules.any();
        let rewrite_styles = self.kept_rules.styles;
        // Tags for other media are kept wherever their rules would be kept as at-rules.
        self.skip_other_media(&mut document, self.kept_rules.styles, self.kept_rules.links);
        let media_type = self.options.media_type.as_deref();
        // `extra_css` is parsed once. It goes last, so only when no fragment CSS follows it.
        let parsed_extra_css = match &self.options.extra_css {
            Some(extra_css) if css.is_none() && !track_selector_cleanup => Some(
                self.extra_css
                    .get_or_init(|| ParsedStylesheet::parse(extra_css, media_type)),
            ),
            _ => None,
        };
        let copy_extra_css = parsed_extra_css.is_none();
        // CSS rules may overlap, and the final set of rules applied to an element depend on
        // selectors' specificity - selectors with higher specificity have more priority.
        // Inlining happens in two major steps:
        //   1. All available styles are mapped to respective elements together with their
        //      selector's specificity. When two rules overlap on the same declaration, then
        //      the one with higher specificity replaces another.
        //   2. Resulting styles are merged into existing "style" tags.
        // Without `@`-rule or selector bookkeeping, which need offsets into one combined
        // stylesheet, `<style>` contents are parsed where they are instead of copied.
        let in_place_styles: Vec<(NodeId, html::Text)> =
            if self.settings.inline_style_tags && !track_selector_cleanup {
                document.style_texts().collect()
            } else {
                Vec::new()
            };
        // Text ranges point into the masked input when template code was masked
        let masked_input = document.masked_input.clone();
        let text_input: &str = masked_input.as_deref().unwrap_or(html);
        let in_place_size: usize = in_place_styles
            .iter()
            .map(|(_, text)| text.as_str(text_input).len())
            .sum();
        let mut size_estimate: usize =
            if self.settings.inline_style_tags && in_place_styles.is_empty() {
                document
                    .styles()
                    .map(|(_, s)| {
                        // Add 1 to account for the extra `\n` char we add between styles
                        s.len().saturating_add(1)
                    })
                    .sum()
            } else {
                0
            };
        if let Some(extra_css) = self.options.extra_css.as_ref().filter(|_| copy_extra_css) {
            size_estimate = size_estimate.saturating_add(extra_css.len());
        }
        if let Some(css) = css {
            size_estimate = size_estimate.saturating_add(css.len());
        }
        let mut css_buffer = CssBuffer::new(track_selector_cleanup);
        css_buffer.raw.reserve(size_estimate);
        if self.settings.inline_style_tags && in_place_styles.is_empty() {
            for (node_id, style) in document.styles() {
                let style_node = track_selector_cleanup.then_some(node_id);
                css_buffer.push(style_node, rewrite_styles, &style, true);
            }
        }
        // Leftovers without a tag of their own go to `<head>`, which fragments do not have.
        let keeps_detached = matches!(mode, InliningMode::Document);
        let keeps_links = self.kept_rules.links && keeps_detached;
        let keeps_extra_css = self.kept_rules.extra_css && keeps_detached;
        if self.settings.load_remote_stylesheets {
            let mut links = document.stylesheets().collect::<Vec<&str>>();
            links.sort_unstable();
            links.dedup();
            for href in &links {
                let url = self.get_full_url(href);
                #[cfg(feature = "stylesheet-cache")]
                if let Some(cache) = self.options.cache.as_ref() {
                    let mut cache = cache.lock();
                    if let Some(cached) = cache.get(url.as_ref()) {
                        css_buffer.push(None, keeps_links, cached, true);
                        continue;
                    }
                }

                let css = retrieve(url.as_ref())?;
                css_buffer.push(None, keeps_links, &css, true);

                #[cfg(feature = "stylesheet-cache")]
                if let Some(cache) = self.options.cache.as_ref() {
                    let mut cache = cache.lock();
                    cache.put(url.into_owned(), css);
                }
            }
        }
        let extra_css_start = css_buffer.raw.len();
        if let Some(extra_css) = self.options.extra_css.as_ref().filter(|_| copy_extra_css) {
            css_buffer.push(None, keeps_extra_css, extra_css, false);
        }
        if let Some(css) = css {
            css_buffer.push(None, keeps_extra_css, css, false);
        }
        let (raw_styles, css_chunks, stylesheet_ends) = css_buffer.into_parts();
        let mut selector_cleanup_state = if track_selector_cleanup {
            Some(SelectorCleanupState::default())
        } else {
            None
        };
        if let (Some(state), Some(chunks)) = (&mut selector_cleanup_state, css_chunks) {
            state.chunks = chunks;
        }
        // Allocating some memory for all the parsed declarations
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_sign_loss,
            clippy::cast_possible_truncation
        )]
        let mut declarations = Vec::with_capacity(
            ((raw_styles.len().saturating_add(in_place_size) as f64 / DECLARATION_SIZE_COEFFICIENT)
                .min(usize::MAX as f64)
                .round() as usize)
                .max(16),
        );
        let mut rule_list = Vec::with_capacity(declarations.capacity() / 3);
        // `@`-rules are not inlined; kept ones are written from their spans.
        let mut spans = track_selector_cleanup.then(Vec::new);
        let mut rule_parser = parser::RuleParser::new(
            &raw_styles,
            &mut declarations,
            &mut rule_list,
            spans.as_mut(),
            media_type,
        );
        for (_, text) in &in_place_styles {
            rule_parser.add_source(text.as_str(text_input));
        }
        for (_, text) in &in_place_styles {
            let mut parser = cssparser::Parser::new(text.as_str(text_input));
            let mut items = cssparser::StyleSheetParser::new(&mut parser, &mut rule_parser);
            parser::collect_rules(&mut items);
        }
        // The parsed `extra_css` takes the place of its copy.
        let unparsed = if parsed_extra_css.is_some() {
            &raw_styles[..extra_css_start]
        } else {
            &raw_styles
        };
        let mut stylesheet_start = 0;
        for &end in stylesheet_ends
            .iter()
            .take_while(|&&end| end <= unparsed.len())
        {
            rule_parser.set_stylesheet_start(stylesheet_start);
            let mut parser = cssparser::Parser::new(&unparsed[stylesheet_start..end]);
            let mut items = cssparser::StyleSheetParser::new(&mut parser, &mut rule_parser);
            parser::collect_rules(&mut items);
            stylesheet_start = end;
        }
        let mut layers = rule_parser.into_layers();
        // Both lists live until serialization, and their capacity is estimated from the CSS size
        shrink_unused_capacity(&mut declarations);
        shrink_unused_capacity(&mut rule_list);
        if let (Some(parsed), Some(extra_css)) = (parsed_extra_css, &self.options.extra_css) {
            // Rules point into the combined CSS when it holds the copy, as offsets are taken there.
            let source = if copy_extra_css {
                &raw_styles[extra_css_start..]
            } else {
                extra_css.as_ref()
            };
            parsed.extend_into(source, &mut declarations, &mut rule_list, &mut layers);
        }
        let spans = spans.unwrap_or_default();
        let ranks = layers.ranks();
        // Important declarations cascade in reverse layer order.
        let last_rank = u32::try_from(layers.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let reversed = |precedence: Precedence| {
            Precedence(last_rank.saturating_sub(precedence.0), precedence.1)
        };
        // Only selectors that match nothing can stay as leftovers, and only in these modes
        let keeps_rule_leftovers = matches!(
            self.settings.keep_uninlined_css,
            KeepUninlinedCss::All | KeepUninlinedCss::Used
        );
        // Compute chunk indices for all rules once, before processing
        let rule_chunk_indices = selector_cleanup_state
            .as_ref()
            .filter(|_| keeps_rule_leftovers)
            .map(|state| compute_rule_chunk_indices(&rule_list, &raw_styles, &state.chunks))
            .unwrap_or_default();
        // Vec indexed by NodeId for O(1) access instead of hash lookups
        let mut styles = html::DocumentStyleMap::new(
            &declarations,
            document.nodes.len(),
            document.elements.len(),
        );
        // Shared by all rules; selector-specific entries are reset as each selector is dropped
        let mut caches = SelectorCaches::default();
        for (rule_id, rule) in rule_list.iter().enumerate() {
            let (start, end) = rule.declarations;
            let rank = ranks[rule.layer];
            for selector in parser::split_selector_list(rule.selectors) {
                let mut matched_any = false;
                // Skip selectors naming a class, ID, or tag absent from the document
                // without compiling them
                if !document.may_match(selector) {
                    if let Some(state) = selector_cleanup_state
                        .as_mut()
                        .filter(|_| keeps_rule_leftovers)
                    {
                        if let Some(chunk_index) =
                            rule_chunk_indices.get(rule_id).copied().flatten()
                        {
                            state.record_usage(SelectorUsage {
                                selector,
                                declarations: (start, end),
                                rule_id,
                                chunk_index,
                                matched: false,
                            });
                        }
                    }
                    continue;
                }
                if let Ok(matching_elements) = document.select(selector, &mut caches) {
                    let precedence = Precedence(rank, matching_elements.specificity());
                    for matching_element in matching_elements {
                        matched_any = true;
                        let element_styles = styles.get_or_insert(matching_element.node_id);
                        if element_styles.is_empty() {
                            element_styles.reserve_exact(end.saturating_sub(start));
                        }
                        // Iterate over pairs of property name & value
                        // Example: `padding`, `0`
                        for (declaration, (name, value)) in
                            (start..end).zip(&declarations[start..end])
                        {
                            let prop_name = name.as_ref();
                            let new = html::StyleEntry {
                                declaration: u32::try_from(declaration)
                                    .expect("Too many declarations"),
                                name_length: u32::try_from(prop_name.len())
                                    .expect("Property name is too long"),
                                precedence,
                            };
                            // Linear search for existing property
                            if let Some(entry) = element_styles.iter_mut().find(|entry| {
                                entry.name_length == new.name_length
                                    && parser::is_same_property(
                                        declarations[entry.declaration as usize].0.as_bytes(),
                                        prop_name.as_bytes(),
                                    )
                            }) {
                                let new_important = parser::strip_important(value).is_some();
                                let old_important = parser::strip_important(
                                    declarations[entry.declaration as usize].1,
                                )
                                .is_some();
                                match (new_important, old_important) {
                                    // Both normal; the later layer, then the higher specificity wins.
                                    (false, false) => {
                                        if entry.precedence <= precedence {
                                            *entry = new;
                                        }
                                    }
                                    // Both important; the earlier layer, then the higher specificity wins.
                                    (true, true) => {
                                        if reversed(entry.precedence) <= reversed(precedence) {
                                            *entry = new;
                                        }
                                    }
                                    // Only the new value is important; it wins.
                                    (true, false) => *entry = new,
                                    // The old value is important and the new one is not; keep
                                    // the old value.
                                    (false, true) => {}
                                }
                            } else {
                                element_styles.push(new);
                            }
                        }
                    }
                }
                if let Some(state) = selector_cleanup_state
                    .as_mut()
                    .filter(|_| keeps_rule_leftovers && !matched_any)
                {
                    if let Some(chunk_index) = rule_chunk_indices.get(rule_id).copied().flatten() {
                        state.record_usage(SelectorUsage {
                            selector,
                            declarations: (start, end),
                            rule_id,
                            chunk_index,
                            matched: matched_any,
                        });
                    }
                }
                // Ignore not parsable selectors. E.g. there is no parser for @media queries
                // Which means that they will fall into this category and will be ignored
            }
        }
        let mut head_style = None;
        if let Some(state) = selector_cleanup_state.as_mut() {
            let leftover = self.settings.keep_uninlined_css;
            let SelectorCleanupState { chunks, usages } = state;
            // Only usages that are kept as leftovers mark their layers as kept.
            usages.retain(|usage| {
                if usage.matched || !chunks[usage.chunk_index].keeps_rules {
                    return usage.matched;
                }
                let (start, end) = usage.declarations;
                start < end
                    && match leftover {
                        KeepUninlinedCss::All => true,
                        KeepUninlinedCss::Used => {
                            !matches_nothing(&document, usage.selector.trim(), &mut caches)
                        }
                        KeepUninlinedCss::None
                        | KeepUninlinedCss::AtRules
                        | KeepUninlinedCss::UsedAtRules => false,
                    }
            });
        }
        if let Some(state) = selector_cleanup_state.as_ref() {
            let mut rewritten: FxHashMap<usize, Cow<'_, str>> =
                FxHashMap::with_capacity_and_hasher(spans.len(), rustc_hash::FxBuildHasher);
            let chunk_of = |start: usize| {
                find_chunk_index(&state.chunks, start).map(|index| &state.chunks[index])
            };
            // Kept `@`-rules are written as their source text.
            for span in &spans {
                if let Span::AtRule { range, .. } = span {
                    if chunk_of(range.start).is_some_and(|chunk| chunk.keeps_rules) {
                        let text = parser::at_rule_text(&raw_styles[range.clone()]);
                        rewritten.insert(range.start, Cow::Borrowed(text.trim()));
                    }
                }
            }
            if matches!(
                self.settings.keep_uninlined_css,
                KeepUninlinedCss::UsedAtRules | KeepUninlinedCss::Used
            ) {
                let mut unused = |selector: &str| matches_nothing(&document, selector, &mut caches);
                for span in &spans {
                    if let Span::AtRule { range, .. } = span {
                        if !chunk_of(range.start).is_some_and(|chunk| chunk.keeps_rules) {
                            continue;
                        }
                        let source = rewritten
                            .get(&range.start)
                            .map_or(&raw_styles[range.clone()], |text| &**text);
                        if let Some(text) = parser::remove_unused_rules(source, &mut unused) {
                            rewritten.insert(range.start, Cow::Owned(text));
                        }
                    }
                }
            }
            for span in &spans {
                if let Span::AtRule { range, .. } = span {
                    match chunk_of(range.start) {
                        Some(chunk) if chunk.keeps_rules => {
                            if let Some(text) = rewritten.get_mut(&range.start) {
                                if parser::is_dropped_at_rule(text) {
                                    *text = Cow::Borrowed("");
                                }
                            }
                        }
                        // Dropped with the other leftovers of its stylesheet.
                        Some(chunk) if chunk.style_node.is_none() => {
                            rewritten.insert(range.start, Cow::Borrowed(""));
                        }
                        _ => {}
                    }
                }
            }
            let kept = KeptCss::new(&raw_styles, &layers, &spans, &rule_list, state, rewritten);
            let mut leftovers = rule_leftovers(state, &raw_styles, &declarations);
            head_style = head_leftovers(state, &mut leftovers, &kept, &spans);
            if self.kept_rules.styles {
                for node_id in document.uncollected_styles() {
                    document.keep_stylesheet(node_id);
                }
                if let Some(delimiters) = &self.template_delimiters {
                    keep_style_tags_with_template_code(
                        state,
                        &mut document,
                        delimiters,
                        &raw_styles,
                        &declarations,
                        &spans,
                    );
                }
            }
            apply_selector_cleanup(state, leftovers, &mut document, &kept, &spans);
        }
        document.serialize(
            target,
            styles,
            self.settings.keep_style_tags,
            self.settings.keep_link_tags,
            self.options.minify_css,
            head_style.as_deref(),
            mode,
            AttributeConversions {
                width: self.options.css_to_attributes,
                height: self.options.css_to_attributes,
                other: self.options.css_to_attributes,
            },
            self.options.keep_classes,
            self.options.keep_ids,
            self.options.keep_important,
            self.options.rewrite_urls_against.as_ref(),
            // Inlined values are slices of `raw_styles`; attributes are checked once decoded.
            if !self.options.resolve_css_variables {
                CssVariables::Keep
            } else if contains_var(raw_styles.as_bytes())
                || in_place_styles
                    .iter()
                    .any(|(_, text)| contains_var(text.as_str(text_input).as_bytes()))
                || parsed_extra_css.is_some_and(|parsed| parsed.has_variables)
                || document.has_var_in_style_attributes()
            {
                let mut registered = Vec::new();
                for (_, text) in &in_place_styles {
                    parser::registered_properties(text.as_str(text_input), &mut registered);
                }
                let mut stylesheet_start = 0;
                for &end in &stylesheet_ends {
                    parser::registered_properties(
                        &raw_styles[stylesheet_start..end],
                        &mut registered,
                    );
                    stylesheet_start = end;
                }
                if let Some(extra_css) = self.options.extra_css.as_ref().filter(|_| !copy_extra_css)
                {
                    parser::registered_properties(extra_css, &mut registered);
                }
                CssVariables::Resolve(registered)
            } else {
                CssVariables::Drop
            },
        )
    }

    /// Inlined styles render on screen unless `media_type` names another medium.
    fn skip_other_media(&self, document: &mut Document<'_>, keep_styles: bool, keep_links: bool) {
        let media_type = self.options.media_type.as_deref().unwrap_or("screen");
        document.skip_other_media(
            |media| parser::media_attribute_applies(media, media_type),
            keep_styles,
            keep_links,
        );
    }

    fn get_full_url<'u>(&self, href: &'u str) -> Cow<'u, str> {
        // Valid absolute URL
        if Url::parse(href).is_ok() {
            return Cow::Borrowed(href);
        }
        if let Some(base_url) = &self.options.base_url {
            // Use the same scheme as the base URL
            if href.starts_with("//") {
                return Cow::Owned(format!("{}:{}", base_url.scheme(), href));
            }
            // Not a URL, then it is a relative URL
            if let Ok(new_url) = base_url.join(href) {
                return Cow::Owned(new_url.into());
            }
        }
        // If it is not a valid URL and there is no base URL specified, we assume a local path
        Cow::Borrowed(href)
    }
}

impl Default for CssInliner<'_> {
    #[inline]
    fn default() -> Self {
        CssInliner::new(InlineOptions::default())
    }
}

/// Inline CSS into `html` with default options. See [`CssInliner::inline`].
///
/// # Errors
///
/// Returns an error if a stylesheet fails to load.
#[inline]
pub fn inline(html: &str) -> Result<String> {
    CssInliner::default().inline(html)
}

/// Inline CSS into `html` with default options and write the document to `target`.
///
/// # Errors
///
/// Returns an error if a stylesheet fails to load or writing to `target` fails.
#[inline]
pub fn inline_to<W: Write>(html: &str, target: &mut W) -> Result<()> {
    CssInliner::default().inline_to(html, target)
}

/// Inline `css` into the HTML fragment `html` with default options. See
/// [`CssInliner::inline_fragment`].
///
/// # Errors
///
/// Returns an error if a stylesheet fails to load.
#[inline]
pub fn inline_fragment(html: &str, css: &str) -> Result<String> {
    CssInliner::default().inline_fragment(html, css)
}

/// Inline `css` into the HTML fragment `html` with default options and write the result to
/// `target`.
///
/// # Errors
///
/// Returns an error if a stylesheet fails to load or writing to `target` fails.
#[inline]
pub fn inline_fragment_to<W: Write>(html: &str, css: &str, target: &mut W) -> Result<()> {
    CssInliner::default().inline_fragment_to(html, css, target)
}

/// Non-blocking [`inline`] with default options. See [`CssInliner::inline_async`].
///
/// # Errors
///
/// Same as [`CssInliner::inline`].
#[cfg(feature = "async")]
pub async fn inline_async(html: &str) -> Result<String> {
    CssInliner::default().inline_async(html).await
}

/// Non-blocking [`inline_to`] with default options.
///
/// # Errors
///
/// Same as [`CssInliner::inline_to`].
#[cfg(feature = "async")]
pub async fn inline_to_async<W: Write>(html: &str, target: &mut W) -> Result<()> {
    CssInliner::default().inline_to_async(html, target).await
}

/// Non-blocking [`inline_fragment`] with default options.
///
/// # Errors
///
/// Same as [`CssInliner::inline_fragment`].
#[cfg(feature = "async")]
pub async fn inline_fragment_async(html: &str, css: &str) -> Result<String> {
    CssInliner::default().inline_fragment_async(html, css).await
}

/// Non-blocking [`inline_fragment_to`] with default options.
///
/// # Errors
///
/// Same as [`CssInliner::inline_fragment_to`].
#[cfg(feature = "async")]
pub async fn inline_fragment_to_async<W: Write>(
    html: &str,
    css: &str,
    target: &mut W,
) -> Result<()> {
    CssInliner::default()
        .inline_fragment_to_async(html, css, target)
        .await
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "stylesheet-cache")]
    use crate::StylesheetCache;
    use crate::{CssInliner, InlineError, InlineOptions};

    #[test]
    fn test_inliner_sync_send() {
        fn assert_send<T: Send + Sync>() {}
        assert_send::<CssInliner<'_>>();
        assert_send::<InlineOptions<'_>>();
        assert_send::<InlineError>();
        #[cfg(feature = "stylesheet-cache")]
        assert_send::<StylesheetCache>();
    }
}
