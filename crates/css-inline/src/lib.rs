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
mod replaced;
mod resolver;
mod tags;

pub use error::InlineError;
pub use html::{ParseTemplateSyntaxError, TemplateSyntax};
use html5ever::tendril::StrTendril;
#[cfg(feature = "stylesheet-cache")]
use lru::LruCache;
pub use replaced::Replacement;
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
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, OnceLock,
    },
};
pub use tags::{KeepUninlinedCss, ParseKeepUninlinedCssError, ParseTagHandlingError, TagHandling};

use html::{
    contains_var, AttributeConversions, CssVariables, Document, HeadStyle, InliningMode, NodeData,
    NodeId, Precedence, TemplateDelimiters,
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
    /// Whether to inline CSS from "style" tags.
    ///
    /// Sometimes HTML may include a lot of boilerplate styles, that are not applicable in every
    /// scenario and it is useful to ignore them and use `extra_css` instead.
    inline_style_tags: Option<bool>,
    /// Keep "style" tags after inlining.
    keep_style_tags: Option<bool>,
    /// Keep "link" tags after inlining.
    keep_link_tags: Option<bool>,
    /// Keep "at-rules" after inlining.
    keep_at_rules: Option<bool>,
    /// Remove trailing semicolons and spaces between properties and values.
    minify_css: bool,
    /// Used for loading external stylesheets via relative URLs.
    base_url: Option<Url>,
    /// Whether to load stylesheets from `link` tags, over the network or from local files.
    /// A `link` tag can point to any URL the process can reach or any file it can read,
    /// so disable this for untrusted HTML.
    load_remote_stylesheets: Option<bool>,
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
    /// Remove selectors that were successfully inlined from inline `<style>` blocks.
    remove_inlined_selectors: Option<bool>,
    /// Remove rules that match no element from the conditional at-rules (`@media`, `@supports`,
    /// ...) kept in the output.
    remove_unused_at_rules: Option<bool>,
    /// Add HTML attributes that repeat inlined CSS for email clients that ignore it.
    css_to_attributes: bool,
    /// Apply `width` HTML attributes from CSS `width` properties on supported elements.
    ///
    /// This is useful for email compatibility with clients like Outlook that ignore CSS width.
    /// Supported elements: `table`, `td`, `th`, `img`.
    apply_width_attributes: bool,
    /// Apply `height` HTML attributes from CSS `height` properties on supported elements.
    ///
    /// This is useful for email compatibility with clients like Outlook that ignore CSS height.
    /// Supported elements: `table`, `td`, `th`, `img`.
    apply_height_attributes: bool,
    /// Substitute `var()` references with the values of the custom properties they refer to
    /// and drop the `--*` declarations from the inlined styles.
    ///
    /// Email clients do not support custom properties; this makes the output work without them.
    resolve_css_variables: bool,
    /// Inline rules from `@media` blocks that apply to this media type, e.g. `print`.
    ///
    /// Queries with media features, such as `(min-width: 600px)`, never apply.
    /// Ignored when `keep_at_rules` is enabled and `inline_style_tags` is disabled.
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
        debug
            .field("inline_style_tags", &self.inline_style_tags)
            .field("keep_style_tags", &self.keep_style_tags)
            .field("keep_link_tags", &self.keep_link_tags)
            .field("base_url", &self.base_url)
            .field("load_remote_stylesheets", &self.load_remote_stylesheets);
        #[cfg(feature = "stylesheet-cache")]
        {
            debug.field("cache", &self.cache);
        }
        debug
            .field("extra_css", &self.extra_css)
            .field("preallocate_node_capacity", &self.preallocate_node_capacity)
            .field("remove_inlined_selectors", &self.remove_inlined_selectors)
            .field("remove_unused_at_rules", &self.remove_unused_at_rules)
            .field("css_to_attributes", &self.css_to_attributes)
            .field("apply_width_attributes", &self.apply_width_attributes)
            .field("apply_height_attributes", &self.apply_height_attributes)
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
    /// `@`-rules rewritten by `remove_unused_at_rules`, by their start offset.
    rewritten: FxHashMap<usize, String>,
}

impl<'a, 'i> KeptCss<'a, 'i> {
    /// Rules stay in the output as kept `@`-rules, as selector cleanup leftovers, or verbatim
    /// when the `<style>` tags are kept as they are.
    fn new(
        source: &'i str,
        layers: &'a Layers<'i>,
        spans: &[Span<'i>],
        rules: &[Rule<'i>],
        cleanup: Option<&SelectorCleanupState<'i>>,
        verbatim_end: usize,
        rewritten: FxHashMap<usize, String>,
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
        if let Some(state) = cleanup {
            for usage in state.usages.iter().filter(|usage| !usage.matched) {
                mark(rules[usage.rule_id].layer);
            }
        }
        // Rules starting before `verbatim_end` stay in `<style>` tags kept as they are.
        let source_start = source.as_ptr() as usize;
        for rule in rules {
            if (rule.selectors.as_ptr() as usize).wrapping_sub(source_start) < verbatim_end {
                mark(rule.layer);
            }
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
    /// `sep`-separated within `@layer` blocks. `@`-rules starting before `at_rules_from` are
    /// skipped, while the layer structure around them stays.
    fn render(
        &self,
        spans: &[Span<'i>],
        range: &Range<usize>,
        at_rules_from: usize,
        mut items: Vec<(usize, String)>,
        sep: &str,
    ) -> Vec<String> {
        let mut blocks = Vec::new();
        for span in spans.iter().filter(|span| range.contains(&span.start())) {
            match span {
                Span::AtRule { range: at_rule, .. } if at_rule.start < at_rules_from => {}
                // An unterminated `@`-rule runs into the following blocks; it ends with its own.
                Span::AtRule { range: at_rule, .. } => items.push((
                    at_rule.start,
                    match self.rewritten.get(&at_rule.start) {
                        Some(text) if at_rule.end <= range.end => text.clone(),
                        _ => self.source[at_rule.start..at_rule.end.min(range.end)]
                            .trim()
                            .to_string(),
                    },
                )),
                Span::LayerStatement {
                    start,
                    prelude,
                    layers,
                } => {
                    if layers.iter().any(|&layer| self.is_kept(layer)) {
                        items.push((*start, format!("@layer {};", prelude.trim())));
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
        self.render_tree(&mut items.into_iter().peekable(), &blocks, range.end, sep)
    }

    /// Blocks are sorted by start and nest, so the blocks starting inside one are its children.
    #[allow(clippy::arithmetic_side_effects)]
    fn render_tree(
        &self,
        items: &mut Peekable<std::vec::IntoIter<(usize, String)>>,
        blocks: &[LayerBlock<'i>],
        end: usize,
        sep: &str,
    ) -> Vec<String> {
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
            let inner = self.render_tree(items, &blocks[i + 1..j], block.range.end, sep);
            let prelude = block.prelude.trim();
            if inner.is_empty() {
                // The block declared the layer; a statement keeps its position.
                if block.created && !prelude.is_empty() && self.is_kept(block.layer) {
                    out.push(format!("@layer {prelude};"));
                }
            } else {
                let is_open = inner
                    .last()
                    .is_some_and(|rule| parser::runs_into_what_follows(rule));
                let inner = inner.join(sep);
                let mut text = if prelude.is_empty() {
                    format!("@layer {{{sep}{inner}")
                } else {
                    format!("@layer {prelude} {{{sep}{inner}")
                };
                // A rule left open by the end of the stylesheet would take in the closing brace
                if !is_open {
                    text.push_str(sep);
                    text.push('}');
                }
                out.push(text);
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
) -> Vec<Vec<(usize, String)>> {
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
                    (remainder.offset, text)
                })
                .collect()
        })
        .collect()
}

/// Leftovers of the stylesheets without a `<style>` tag of their own, in application order, with
/// `@import` rules and the `@layer` statements before them first.
fn head_leftovers<'i>(
    state: &SelectorCleanupState<'i>,
    leftovers: &mut [Vec<(usize, String)>],
    kept: &KeptCss<'_, 'i>,
    spans: &[Span<'i>],
) -> Option<String> {
    let mut imports = Vec::new();
    let mut rest = Vec::new();
    for (chunk, items) in state.chunks.iter().zip(leftovers) {
        if chunk.style_node.is_some() || !chunk.keeps_rules {
            continue;
        }
        let rules = kept.render(spans, &chunk.range, 0, std::mem::take(items), "\n");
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
    leftovers: Vec<Vec<(usize, String)>>,
    document: &mut Document<'_>,
    requested_keep_style_tags: bool,
    keeps_uninlined_css: bool,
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
        let rules = kept.render(spans, &chunk.range, 0, items, "\n");
        if rules.is_empty() && !(keeps_uninlined_css && document.has_uncollected_css(node_id)) {
            handle_empty_remainder(document, chunk, requested_keep_style_tags);
            continue;
        }
        overwrite_style_node(document, node_id, &rules);
        document.keep_stylesheet(node_id);
    }
}

fn handle_empty_remainder(
    document: &mut Document<'_>,
    chunk: &CssChunk,
    requested_keep_style_tags: bool,
) {
    if let Some(node_id) = chunk.style_node {
        if requested_keep_style_tags {
            overwrite_style_node(document, node_id, &[]);
        } else {
            document.detach_node(node_id);
        }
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
fn overwrite_style_node(document: &mut Document<'_>, node_id: NodeId, rules: &[String]) {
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
            let mut joined = StrTendril::new();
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
    /// Whether to inline CSS from `style` tags.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `style_tags`: `TagHandling::Inline` for `true`, `TagHandling::Remove` or `TagHandling::Keep` for `false`; set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn inline_style_tags(mut self, inline_style_tags: bool) -> Self {
        self.inline_style_tags = Some(inline_style_tags);
        self
    }

    /// Keep `style` tags after inlining.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `style_tags(TagHandling::Keep)` without inlining, or `keep_uninlined_css(KeepUninlinedCss::All)` with it (`KeepUninlinedCss::Used` with `remove_unused_at_rules`); set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn keep_style_tags(mut self, keep_style_tags: bool) -> Self {
        self.keep_style_tags = Some(keep_style_tags);
        self
    }

    /// Keep `link` tags after inlining.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `link_tags`: `TagHandling::Keep` keeps the tag without loading the stylesheet, `TagHandling::Inline` loads it and removes the tag; set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn keep_link_tags(mut self, keep_link_tags: bool) -> Self {
        self.keep_link_tags = Some(keep_link_tags);
        self
    }

    /// Keep at-rules such as `@media` in a `style` tag after inlining.
    /// Fragment inlining returns [`InlineError::UnsupportedFragmentOption`] when this is `true`
    /// and none of `style_tags`, `link_tags` and `keep_uninlined_css` is set.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `keep_uninlined_css(KeepUninlinedCss::AtRules)` (`KeepUninlinedCss::UsedAtRules` with `remove_unused_at_rules`); set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn keep_at_rules(mut self, keep_at_rules: bool) -> Self {
        self.keep_at_rules = Some(keep_at_rules);
        self
    }

    /// Remove trailing semicolons and spaces between properties and values.
    #[must_use]
    pub fn minify_css(mut self, minify_css: bool) -> Self {
        self.minify_css = minify_css;
        self
    }

    /// Base URL for relative stylesheet `link` hrefs.
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<Option<Url>>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Load stylesheets from `link` tags, over the network or from local files. Disable for
    /// untrusted HTML.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `link_tags`: `TagHandling::Inline` for `true`, `TagHandling::Remove` or `TagHandling::Keep` for `false`; set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn load_remote_stylesheets(mut self, load_remote_stylesheets: bool) -> Self {
        self.load_remote_stylesheets = Some(load_remote_stylesheets);
        self
    }

    /// Cache for external stylesheets.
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

    /// Resolver that loads external stylesheets.
    #[must_use]
    pub fn resolver(mut self, resolver: Arc<dyn StylesheetResolver>) -> Self {
        self.resolver = resolver;
        self
    }

    /// Remove inlined selectors from `<style>` blocks and keep the blocks for rules that could not
    /// be inlined, even when `keep_style_tags` is `false`. Fragment inlining drops rules from the
    /// `css` argument and `extra_css` that could not be inlined.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `keep_uninlined_css(KeepUninlinedCss::All)` (`KeepUninlinedCss::Used` with `remove_unused_at_rules`); set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn remove_inlined_selectors(mut self, enabled: bool) -> Self {
        self.remove_inlined_selectors = Some(enabled);
        self
    }

    /// Remove rules that match no element from the conditional at-rules (`@media`, `@supports`,
    /// ...) kept in the output. Needs `keep_at_rules` or the deprecated `remove_inlined_selectors`;
    /// with [`InlineOptions::keep_uninlined_css`] use [`KeepUninlinedCss::UsedAtRules`] or
    /// [`KeepUninlinedCss::Used`] instead.
    #[must_use]
    #[deprecated(
        since = "0.29.0",
        note = "Use `keep_uninlined_css(KeepUninlinedCss::UsedAtRules)` or `keep_uninlined_css(KeepUninlinedCss::Used)`; set both `link_tags` and `keep_uninlined_css`, their defaults change in 1.0"
    )]
    pub fn remove_unused_at_rules(mut self, enabled: bool) -> Self {
        self.remove_unused_at_rules = Some(enabled);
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

    /// Add `width` HTML attributes from CSS `width` properties on `table`, `td`, `th` and `img`,
    /// for email clients that ignore CSS `width`.
    #[must_use]
    #[deprecated(since = "0.29.0", note = "Use `css_to_attributes`")]
    pub fn apply_width_attributes(mut self, apply: bool) -> Self {
        self.apply_width_attributes = apply;
        self
    }

    /// Add `height` HTML attributes from CSS `height` properties on `table`, `td`, `th` and `img`,
    /// for email clients that ignore CSS `height`.
    #[must_use]
    #[deprecated(since = "0.29.0", note = "Use `css_to_attributes`")]
    pub fn apply_height_attributes(mut self, apply: bool) -> Self {
        self.apply_height_attributes = apply;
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
    /// Ignored when `keep_at_rules` is enabled and `inline_style_tags` is disabled.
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
    ///
    /// The options it replaces, `inline_style_tags`, `keep_style_tags` and
    /// `remove_inlined_selectors`, must agree with it, or inlining returns
    /// [`InlineError::ConflictingOptions`].
    #[must_use]
    pub fn style_tags(mut self, handling: TagHandling) -> Self {
        self.style_tags = Some(handling);
        self
    }

    /// What happens to `<link rel="stylesheet">` tags and their CSS. Default:
    /// [`TagHandling::Inline`].
    ///
    /// Inlining loads the stylesheets over the network or from local files; a `link` tag can
    /// point to any URL the process can reach or any file it can read, so use
    /// [`TagHandling::Keep`] or [`TagHandling::Remove`] for untrusted HTML.
    ///
    /// The options it replaces, `load_remote_stylesheets` and `keep_link_tags`, must agree with it,
    /// or inlining returns [`InlineError::ConflictingOptions`].
    #[must_use]
    pub fn link_tags(mut self, handling: TagHandling) -> Self {
        self.link_tags = Some(handling);
        self
    }

    /// Which CSS that was not inlined stays in the output. Inlined `<style>` tags keep theirs in
    /// place and are removed when nothing is left. Inlined `<link>` tags and `extra_css` keep
    /// theirs in a new `<style>` at the end of `<head>`, which fragments do not get. Tags kept as
    /// written are not changed.
    ///
    /// The options it replaces, such as `keep_at_rules`, must agree with it, or inlining returns
    /// [`InlineError::ConflictingOptions`].
    #[must_use]
    pub fn keep_uninlined_css(mut self, kept: KeepUninlinedCss) -> Self {
        self.keep_uninlined_css = Some(kept);
        self
    }

    /// The `style_tags`, `link_tags` and `keep_uninlined_css` values to set in place of the
    /// deprecated options set here.
    // Public for the bindings.
    #[doc(hidden)]
    #[must_use]
    pub fn replacement(&self) -> Replacement {
        replaced::replacement(self)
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
            inline_style_tags: None,
            keep_style_tags: None,
            keep_link_tags: None,
            keep_at_rules: None,
            minify_css: false,
            base_url: None,
            load_remote_stylesheets: None,
            #[cfg(feature = "stylesheet-cache")]
            cache: None,
            extra_css: None,
            preallocate_node_capacity: 32,
            resolver: Arc::new(DefaultStylesheetResolver::new()),
            remove_inlined_selectors: None,
            remove_unused_at_rules: None,
            css_to_attributes: false,
            apply_width_attributes: false,
            apply_height_attributes: false,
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

/// Option values inlining runs with, after replaced options are resolved.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy)]
struct Settings {
    inline_style_tags: bool,
    keep_style_tags: bool,
    keep_link_tags: bool,
    keep_at_rules: bool,
    load_remote_stylesheets: bool,
    remove_unused_at_rules: bool,
    /// Set when any of `style_tags`, `link_tags` or `keep_uninlined_css` is.
    keep_uninlined_css: Option<KeepUninlinedCss>,
}

/// Unset options whose default in css-inline 1.0 changes the output of calls made with a
/// [`CssInliner`], each with the value that keeps the output. See
/// [`CssInliner::default_changes`].
// Public for the bindings.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DefaultChanges {
    /// Set when CSS that [`KeepUninlinedCss::AtRules`] keeps was removed: an at-rule, or a
    /// `<style>` or `<link>` tag for another medium.
    pub keep_uninlined_css: Option<KeepUninlinedCss>,
    /// Set when a `<link rel="stylesheet">` was loaded or removed.
    pub link_tags: Option<TagHandling>,
}

const UNINLINED_CSS_REMOVED: u8 = 1;
const LINK_TAGS_INLINED: u8 = 2;

/// CSS inliner. Build it once with [`CssInliner::options`] and reuse it across calls and threads.
///
/// `'a` is the lifetime of borrowed string options such as `extra_css`. Pass owned strings for a
/// `CssInliner<'static>`.
#[allow(clippy::struct_excessive_bools)]
pub struct CssInliner<'a> {
    options: InlineOptions<'a>,
    settings: Settings,
    /// Replaced options that conflict with the options replacing them.
    conflict: Option<String>,
    kept_rules: KeptRules,
    /// Keep `style` tags whose `media` attribute does not apply.
    keep_other_media_styles: bool,
    /// Keep `link` tags whose `media` attribute does not apply.
    keep_other_media_links: bool,
    /// `extra_css`, parsed on first use.
    extra_css: OnceLock<ParsedStylesheet>,
    template_delimiters: Option<TemplateDelimiters>,
    /// `keep_uninlined_css` and the options it replaces are unset or resolve to `none`.
    watches_uninlined_css: bool,
    /// `link_tags` and the options it replaces are unset.
    watches_link_tags: bool,
    /// What calls so far found for [`CssInliner::default_changes`].
    default_changes: AtomicU8,
}

impl std::fmt::Debug for CssInliner<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CssInliner")
            .field("options", &self.options)
            .finish()
    }
}

/// Alias for [`CssInliner`].
#[deprecated(since = "0.28.0", note = "Renamed to `CssInliner`")]
pub type CSSInliner<'a> = CssInliner<'a>;

const GROWTH_COEFFICIENT: f64 = 1.5;
// A rough coefficient to calculate the number of individual declarations based on the total CSS size.
// Stylesheets average 40-80 bytes per declaration.
const DECLARATION_SIZE_COEFFICIENT: f64 = 60.0;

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
        let watches_uninlined_css = options.keep_uninlined_css.is_none()
            && options.keep_at_rules.is_none()
            && replaced::replacement(&options).keep_uninlined_css == KeepUninlinedCss::None;
        let watches_link_tags = options.link_tags.is_none()
            && options.load_remote_stylesheets.is_none()
            && options.keep_link_tags.is_none();
        let (resolved, conflict) = match replaced::resolve(&options) {
            Ok(resolved) => (resolved, None),
            Err(message) => (None, Some(message)),
        };
        let (settings, kept_rules, keep_other_media_styles, keep_other_media_links) =
            if let Some(resolved) = resolved {
                let keeps = resolved.keep_uninlined_css != KeepUninlinedCss::None;
                let kept_rules = KeptRules {
                    styles: keeps && resolved.style_tags == TagHandling::Inline,
                    links: keeps && resolved.link_tags == TagHandling::Inline,
                    extra_css: keeps,
                };
                (
                    Settings {
                        inline_style_tags: resolved.style_tags == TagHandling::Inline,
                        keep_style_tags: resolved.style_tags == TagHandling::Keep,
                        keep_link_tags: resolved.link_tags == TagHandling::Keep,
                        keep_at_rules: false,
                        load_remote_stylesheets: resolved.link_tags == TagHandling::Inline,
                        remove_unused_at_rules: false,
                        keep_uninlined_css: Some(resolved.keep_uninlined_css),
                    },
                    kept_rules,
                    kept_rules.styles,
                    kept_rules.links,
                )
            } else {
                let inline_style_tags = options.inline_style_tags.unwrap_or(true);
                let keep_at_rules = options.keep_at_rules.unwrap_or(false);
                let rewrite =
                    options.remove_inlined_selectors.unwrap_or(false) && inline_style_tags;
                (
                    Settings {
                        inline_style_tags,
                        keep_style_tags: options.keep_style_tags.unwrap_or(false),
                        keep_link_tags: options.keep_link_tags.unwrap_or(false),
                        keep_at_rules,
                        load_remote_stylesheets: options.load_remote_stylesheets.unwrap_or(true),
                        remove_unused_at_rules: options.remove_unused_at_rules.unwrap_or(false),
                        keep_uninlined_css: None,
                    },
                    KeptRules {
                        styles: rewrite,
                        links: rewrite,
                        extra_css: rewrite,
                    },
                    keep_at_rules || rewrite,
                    keep_at_rules,
                )
            };
        CssInliner {
            template_delimiters: TemplateDelimiters::new(&options.template_syntax),
            options,
            settings,
            conflict,
            kept_rules,
            keep_other_media_styles,
            keep_other_media_links,
            extra_css: OnceLock::new(),
            watches_uninlined_css,
            watches_link_tags,
            default_changes: AtomicU8::new(0),
        }
    }

    /// Unset options whose default in css-inline 1.0 changed the output of a call made with
    /// this inliner so far, each with the value that keeps the output.
    // Public for the bindings.
    #[doc(hidden)]
    #[must_use]
    pub fn default_changes(&self) -> DefaultChanges {
        let found = self.default_changes.load(Ordering::Relaxed);
        DefaultChanges {
            keep_uninlined_css: (found & UNINLINED_CSS_REMOVED != 0)
                .then_some(KeepUninlinedCss::None),
            // Without `link_tags` and the options it replaces, `<link>` tags are inlined.
            link_tags: (found & LINK_TAGS_INLINED != 0).then_some(TagHandling::Inline),
        }
    }

    /// Default options. Change them and call [`InlineOptions::build`].
    ///
    /// # Examples
    ///
    /// Set the base URL:
    ///
    /// ```rust
    /// use css_inline::{CssInliner, Url};
    /// # fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let url = Url::parse("https://api.example.com")?;
    /// let inliner = CssInliner::options()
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
    /// Returns an error if a stylesheet fails to load or options conflict.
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
    /// Returns an error if a stylesheet fails to load, options conflict, or writing to `target`
    /// fails.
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
    /// Returns an error if a stylesheet fails to load, options conflict, or `keep_at_rules` is
    /// enabled without the options that replace it.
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
    /// Returns an error if a stylesheet fails to load, options conflict, `keep_at_rules` is enabled
    /// without the options that replace it, or writing to `target` fails.
    pub fn inline_fragment_to<W: Write>(
        &self,
        html: &str,
        css: &str,
        target: &mut W,
    ) -> Result<()> {
        self.check_fragment_options()?;
        self.inline_to_impl(html, Some(css), target, InliningMode::Fragment, &|url| {
            self.options.resolver.retrieve(url)
        })
    }

    fn check_options(&self) -> Result<()> {
        match &self.conflict {
            Some(message) => Err(InlineError::ConflictingOptions {
                message: message.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Kept `@`-rules go to `<head>`, which fragments do not have.
    #[allow(deprecated)]
    fn check_fragment_options(&self) -> Result<()> {
        self.check_options()?;
        if self.settings.keep_at_rules {
            return Err(InlineError::UnsupportedFragmentOption);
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
        self.check_fragment_options()?;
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
        let skipped = self.skip_other_media(
            &mut document,
            self.keep_other_media_styles,
            self.keep_other_media_links,
        );
        let mut found = 0;
        let mut loaded_link = false;
        if self.watches_uninlined_css
            && ((skipped.styles
                && self.settings.inline_style_tags
                && !self.settings.keep_style_tags)
                || (skipped.links
                    && self.settings.load_remote_stylesheets
                    && !self.settings.keep_link_tags))
        {
            found |= UNINLINED_CSS_REMOVED;
        }
        // The styles are collected only for their `@`-rules, which stay as they are.
        let at_rules_only = self.settings.keep_at_rules && !self.settings.inline_style_tags;
        let media_type = self
            .options
            .media_type
            .as_deref()
            .filter(|_| !at_rules_only);
        // `extra_css` is parsed once. It goes last, so only when no fragment CSS follows it.
        let parsed_extra_css = match &self.options.extra_css {
            Some(extra_css) if css.is_none() && !track_selector_cleanup => {
                Some(self.extra_css.get_or_init(|| {
                    ParsedStylesheet::parse(extra_css, media_type, self.settings.keep_at_rules)
                }))
            }
            _ => None,
        };
        // Kept `@`-rules are rendered from the combined CSS, so `extra_css` is still copied there.
        let copy_extra_css = parsed_extra_css.is_none() || self.settings.keep_at_rules;
        // CSS rules may overlap, and the final set of rules applied to an element depend on
        // selectors' specificity - selectors with higher specificity have more priority.
        // Inlining happens in two major steps:
        //   1. All available styles are mapped to respective elements together with their
        //      selector's specificity. When two rules overlap on the same declaration, then
        //      the one with higher specificity replaces another.
        //   2. Resulting styles are merged into existing "style" tags.
        // Without `@`-rule or selector bookkeeping, which need offsets into one combined
        // stylesheet, `<style>` contents are parsed where they are instead of copied.
        let in_place_styles: Vec<(NodeId, html::Text)> = if self.settings.inline_style_tags
            && !self.settings.keep_at_rules
            && !track_selector_cleanup
        {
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
        if (self.settings.inline_style_tags || self.settings.keep_at_rules)
            && in_place_styles.is_empty()
        {
            for (node_id, style) in document.styles() {
                let style_node = track_selector_cleanup.then_some(node_id);
                css_buffer.push(style_node, rewrite_styles, &style, true);
            }
        }
        let styles_end = css_buffer.raw.len();
        // Leftovers without a tag of their own go to `<head>`, which fragments do not have.
        let keeps_detached =
            self.settings.keep_uninlined_css.is_none() || matches!(mode, InliningMode::Document);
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
                        loaded_link = true;
                        continue;
                    }
                }

                let css = retrieve(url.as_ref())?;
                css_buffer.push(None, keeps_links, &css, true);
                loaded_link = true;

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
        // `@`-rules are not inlined. `keep_at_rules` moves them to a new `<style>` and selector
        // cleanup keeps them in the rewritten ones, so both need their spans.
        let mut spans = (self.settings.keep_at_rules || track_selector_cleanup).then(Vec::new);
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
        for (node_id, text) in &in_place_styles {
            // `data-css-inline="keep"` tags stay as written, at-rules included.
            rule_parser
                .find_at_rules(self.watches_uninlined_css && !document.is_marked_keep(*node_id));
            let mut parser = cssparser::Parser::new(text.as_str(text_input));
            let mut items = cssparser::StyleSheetParser::new(&mut parser, &mut rule_parser);
            parser::collect_rules(&mut items);
        }
        // Only linked stylesheets follow. Fragments keep only the at-rules of their `<style>` tags;
        // `<link>` tags that are loaded and kept have no tag handling to keep them under.
        rule_parser.find_at_rules(
            self.watches_uninlined_css
                && matches!(mode, InliningMode::Document)
                && !self.settings.keep_link_tags,
        );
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
        if rule_parser.found_at_rule
            || (self.watches_uninlined_css
                && parsed_extra_css.is_some_and(|parsed| parsed.has_at_rules))
        {
            found |= UNINLINED_CSS_REMOVED;
        }
        let mut layers = rule_parser.into_layers();
        // Both lists live until serialization, and their capacity is estimated from the CSS size
        declarations.shrink_to_fit();
        rule_list.shrink_to_fit();
        if let (Some(parsed), Some(extra_css)) = (parsed_extra_css, &self.options.extra_css) {
            // Rules point into the combined CSS when it holds the copy, as offsets are taken there.
            let source = if copy_extra_css {
                &raw_styles[extra_css_start..]
            } else {
                extra_css.as_ref()
            };
            parsed.extend_into(
                source,
                &mut declarations,
                &mut rule_list,
                &mut layers,
                spans.as_mut().map(|spans| (spans, extra_css_start)),
            );
        }
        let spans = spans.unwrap_or_default();
        if at_rules_only {
            // The `<style>` tags were collected only for their `@`-rules.
            let rest = raw_styles[styles_end..].as_ptr();
            rule_list.retain(|rule| rule.selectors.as_ptr() >= rest);
        }
        let ranks = layers.ranks();
        // Important declarations cascade in reverse layer order.
        let last_rank = u32::try_from(layers.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let reversed = |precedence: Precedence| {
            Precedence(last_rank.saturating_sub(precedence.0), precedence.1)
        };
        // Compute chunk indices for all rules once, before processing
        let rule_chunk_indices = selector_cleanup_state
            .as_ref()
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
                    if let Some(state) = selector_cleanup_state.as_mut() {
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
                if let Some(state) = selector_cleanup_state.as_mut() {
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
        if let (Some(state), Some(leftover)) = (
            selector_cleanup_state.as_mut(),
            self.settings.keep_uninlined_css,
        ) {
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
        let mut head_style = None;
        if self.settings.keep_at_rules || selector_cleanup_state.is_some() {
            let mut rewritten = FxHashMap::default();
            // `keep_uninlined_css` writes the `@`-rules it keeps as their source text.
            let leftover_chunks = selector_cleanup_state
                .as_ref()
                .filter(|_| self.settings.keep_uninlined_css.is_some())
                .map_or(&[][..], |state| state.chunks.as_slice());
            let chunk_of = |start: usize| {
                find_chunk_index(leftover_chunks, start).map(|index| &leftover_chunks[index])
            };
            for span in &spans {
                if let Span::AtRule { range, .. } = span {
                    if chunk_of(range.start).is_some_and(|chunk| chunk.keeps_rules) {
                        let text = parser::at_rule_text(&raw_styles[range.clone()]);
                        rewritten.insert(range.start, text.trim().to_string());
                    }
                }
            }
            let removes_unused_css = matches!(
                self.settings.keep_uninlined_css,
                Some(KeepUninlinedCss::UsedAtRules | KeepUninlinedCss::Used)
            );
            if self.settings.remove_unused_at_rules || removes_unused_css {
                let mut unused = |selector: &str| matches_nothing(&document, selector, &mut caches);
                // `<style>` tags kept as written keep their `@`-rules as written too.
                let from = if self.settings.keep_style_tags && !rewrite_styles {
                    styles_end
                } else {
                    0
                };
                for span in &spans {
                    if let Span::AtRule { range, .. } = span {
                        let pruned = (self.settings.remove_unused_at_rules && range.start >= from)
                            || (removes_unused_css
                                && chunk_of(range.start).is_some_and(|chunk| chunk.keeps_rules));
                        if !pruned {
                            continue;
                        }
                        let source = rewritten
                            .get(&range.start)
                            .map_or(&raw_styles[range.clone()], String::as_str);
                        if let Some(text) = parser::remove_unused_rules(source, &mut unused) {
                            rewritten.insert(range.start, text);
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
                                    text.clear();
                                }
                            }
                        }
                        // Dropped with the other leftovers of its stylesheet.
                        Some(chunk) if chunk.style_node.is_none() => {
                            rewritten.insert(range.start, String::new());
                        }
                        _ => {}
                    }
                }
            }
            let kept = KeptCss::new(
                &raw_styles,
                &layers,
                &spans,
                &rule_list,
                selector_cleanup_state.as_ref(),
                if !self.settings.keep_style_tags || rewrite_styles {
                    0
                } else if self.settings.keep_uninlined_css.is_some() {
                    styles_end
                } else {
                    usize::MAX
                },
                rewritten,
            );
            let mut leftovers = selector_cleanup_state
                .as_ref()
                .map(|state| rule_leftovers(state, &raw_styles, &declarations))
                .unwrap_or_default();
            if let Some(state) = selector_cleanup_state
                .as_ref()
                .filter(|_| self.settings.keep_uninlined_css.is_some())
            {
                head_style =
                    head_leftovers(state, &mut leftovers, &kept, &spans).map(HeadStyle::Last);
            }
            // Stylesheets without a `<style>` tag of their own keep their leftovers in the new one.
            let detached: Vec<(usize, String)> = selector_cleanup_state
                .as_ref()
                .map(|state| {
                    state
                        .chunks
                        .iter()
                        .zip(&mut leftovers)
                        .filter(|(chunk, _)| chunk.style_node.is_none() && chunk.keeps_rules)
                        .flat_map(|(_, items)| std::mem::take(items))
                        .collect()
                })
                .unwrap_or_default();
            if self.settings.keep_uninlined_css.is_none()
                && (self.settings.keep_at_rules || track_selector_cleanup)
            {
                // `<style>` `@`-rules stay in their blocks when the blocks are kept or rewritten;
                // only the rest (remote stylesheets, `extra_css`) goes to the new `<style>`, with
                // the layer order declared before it.
                // Stylesheets come in order: `<style>` tags, `<link>` tags, then `extra_css`.
                let at_rules_end = raw_styles.len();
                let at_rules_from = if self.settings.keep_style_tags || rewrite_styles {
                    styles_end
                } else {
                    0
                };
                let has_at_rules = at_rules_from == 0
                    || !detached.is_empty()
                    || spans.iter().any(|span| {
                        !matches!(span, Span::LayerBlock { .. })
                            && (at_rules_from..at_rules_end).contains(&span.start())
                    });
                if has_at_rules {
                    let rules =
                        kept.render(&spans, &(0..at_rules_end), at_rules_from, detached, " ");
                    head_style = (!rules.is_empty())
                        .then(|| HeadStyle::First(format!("{} ", rules.join(" "))));
                }
            }
            if let Some(state) = selector_cleanup_state.as_ref() {
                if self.settings.keep_uninlined_css.is_some() && rewrite_styles {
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
                apply_selector_cleanup(
                    state,
                    leftovers,
                    &mut document,
                    self.settings.keep_style_tags,
                    self.settings.keep_uninlined_css.is_some(),
                    &kept,
                    &spans,
                );
            }
        }
        let removed_link = document.serialize(
            target,
            styles,
            self.settings.keep_style_tags,
            self.settings.keep_link_tags,
            self.options.minify_css,
            head_style.as_ref(),
            mode,
            AttributeConversions {
                width: self.options.css_to_attributes || self.options.apply_width_attributes,
                height: self.options.css_to_attributes || self.options.apply_height_attributes,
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
        )?;
        if self.watches_link_tags && (loaded_link || removed_link) {
            found |= LINK_TAGS_INLINED;
        }
        self.default_changes.fetch_or(found, Ordering::Relaxed);
        Ok(())
    }

    /// Inlined styles render on screen unless `media_type` names another medium.
    fn skip_other_media(
        &self,
        document: &mut Document<'_>,
        keep_styles: bool,
        keep_links: bool,
    ) -> html::SkippedTags {
        let media_type = self.options.media_type.as_deref().unwrap_or("screen");
        document.skip_other_media(
            |media| parser::media_attribute_applies(media, media_type),
            keep_styles,
            keep_links,
        )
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
