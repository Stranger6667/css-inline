use crate::html::contains_var;
use cssparser::{ParserState, Token};
use std::{borrow::Cow, ops::Range};

pub(crate) struct CSSDeclarationListParser;

pub(crate) type Name<'i> = cssparser::CowRcStr<'i>;
pub(crate) type Declaration<'i> = (Name<'i>, &'i str);

/// A style rule: its selector list, the range of its declarations and the layer it belongs to.
#[derive(Debug)]
pub(crate) struct Rule<'i> {
    pub(crate) selectors: &'i str,
    pub(crate) declarations: (usize, usize),
    pub(crate) layer: LayerId,
}

/// Split a selector list on its top-level commas, leaving commas inside `()`, `[]`, strings,
/// comments and escapes intact.
pub(crate) fn split_selector_list(list: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(list);
    std::iter::from_fn(move || {
        let current = rest?;
        if let Some(comma) = top_level_comma(current) {
            let (selector, tail) = current.split_at(comma);
            rest = tail.strip_prefix(',');
            Some(selector)
        } else {
            rest = None;
            Some(current)
        }
    })
}

#[derive(Clone, Copy)]
enum Scan {
    Code,
    String(u8),
    Comment,
}

fn top_level_comma(list: &str) -> Option<usize> {
    let bytes = list.as_bytes();
    let comma = memchr::memchr(b',', bytes)?;
    // Without these bytes nothing before the comma can nest, quote, comment or escape it
    let prefix = &bytes[..comma];
    if memchr::memchr3(b'(', b'[', b'\\', prefix).is_none()
        && memchr::memchr3(b'"', b'\'', b'/', prefix).is_none()
    {
        return Some(comma);
    }
    top_level_comma_scan(list)
}

fn top_level_comma_scan(list: &str) -> Option<usize> {
    let mut scan = Scan::Code;
    let mut depth = 0usize;
    let mut escaped = false;
    let mut previous = 0u8;
    for (idx, &byte) in list.as_bytes().iter().enumerate() {
        // Every special byte is ASCII, so an escape never hides one inside a multibyte char
        if escaped {
            escaped = false;
            previous = 0;
            continue;
        }
        match scan {
            Scan::Comment => {
                if previous == b'*' && byte == b'/' {
                    scan = Scan::Code;
                    previous = 0;
                    continue;
                }
            }
            Scan::String(quote) => {
                if byte == b'\\' {
                    escaped = true;
                } else if byte == quote {
                    scan = Scan::Code;
                }
            }
            Scan::Code => match byte {
                b'\\' => escaped = true,
                b'"' | b'\'' => scan = Scan::String(byte),
                b'*' if previous == b'/' => {
                    scan = Scan::Comment;
                    previous = 0;
                    continue;
                }
                b'(' | b'[' => depth = depth.saturating_add(1),
                b')' | b']' => depth = depth.saturating_sub(1),
                b',' if depth == 0 => return Some(idx),
                _ => {}
            },
        }
        previous = byte;
    }
    None
}

/// Index into [`Layers`]; `0` is the implicit layer of unlayered rules.
pub(crate) type LayerId = usize;

#[derive(Debug)]
struct Layer<'i> {
    parent: LayerId,
    /// Last segment of the layer name; `None` for the root and anonymous layers.
    name: Option<&'i str>,
}

/// Cascade layers in order of first appearance; children always follow their parent.
#[derive(Debug)]
pub(crate) struct Layers<'i>(Vec<Layer<'i>>);

impl<'i> Layers<'i> {
    fn new() -> Self {
        Layers(vec![Layer {
            parent: 0,
            name: None,
        }])
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn parent(&self, id: LayerId) -> LayerId {
        self.0[id].parent
    }

    /// Find or create the layer `name` (possibly dotted) within `parent`.
    /// Returns its id and whether any part of it is new.
    fn register(&mut self, parent: LayerId, name: &'i str) -> (LayerId, bool) {
        let mut id = parent;
        let mut created = false;
        for segment in name.split('.') {
            let child = self
                .0
                .iter()
                .position(|layer| layer.parent == id && layer.name == Some(segment));
            id = child.unwrap_or_else(|| {
                created = true;
                self.push(id, Some(segment))
            });
        }
        (id, created)
    }

    fn push(&mut self, parent: LayerId, name: Option<&'i str>) -> LayerId {
        self.0.push(Layer { parent, name });
        self.0.len().saturating_sub(1)
    }

    /// Rank layers in post-order of the layer tree: sublayers first, then the layer's own
    /// rules; the unlayered root comes last. Normal declarations in higher-ranked layers win,
    /// important ones in lower-ranked layers.
    #[allow(clippy::arithmetic_side_effects)]
    pub(crate) fn ranks(&self) -> Vec<u32> {
        let mut children: Vec<Vec<LayerId>> = vec![Vec::new(); self.0.len()];
        for (id, layer) in self.0.iter().enumerate().skip(1) {
            children[layer.parent].push(id);
        }
        let mut ranks = vec![0; self.0.len()];
        let mut rank = 0;
        let mut stack = vec![(0, 0)];
        while let Some((id, next)) = stack.last_mut() {
            if let Some(&child) = children[*id].get(*next) {
                *next += 1;
                stack.push((child, 0));
            } else {
                ranks[*id] = rank;
                rank += 1;
                stack.pop();
            }
        }
        ranks
    }
}

/// `@`-rules that the output keeps, in source offsets of the combined CSS.
#[derive(Debug)]
pub(crate) enum Span<'i> {
    /// Verbatim `@`-rule text and the layer it is in.
    AtRule { range: Range<usize>, layer: LayerId },
    /// `@layer a, b;`
    LayerStatement {
        start: usize,
        prelude: &'i str,
        layers: Vec<LayerId>,
    },
    /// `@layer a { ... }`; the range covers the block contents.
    LayerBlock {
        range: Range<usize>,
        prelude: &'i str,
        layer: LayerId,
        created: bool,
    },
}

impl Span<'_> {
    pub(crate) fn start(&self) -> usize {
        match self {
            Span::AtRule { range, .. } | Span::LayerBlock { range, .. } => range.start,
            Span::LayerStatement { start, .. } => *start,
        }
    }
}

/// Parser for a rule list: style rules are collected with their declarations, `@layer` blocks
/// are parsed recursively, and every other `@`-rule is rejected so the caller sees its span.
pub(crate) struct RuleParser<'d, 'i> {
    source: &'i str,
    declarations: &'d mut Vec<Declaration<'i>>,
    rules: &'d mut Vec<Rule<'i>>,
    spans: Option<&'d mut Vec<Span<'i>>>,
    layers: Layers<'i>,
    /// The layer of the block being parsed.
    layer: LayerId,
    /// Depth of enclosing conditional group rules (`@media` etc.). Their rules are not inlined
    /// and are kept verbatim, but the layers they declare are registered as if the condition
    /// held: css-inline cannot evaluate it.
    skipped: usize,
    /// Whether the source may contain `@layer`; otherwise conditional rules are not walked.
    has_layers: bool,
    /// `@media` blocks that apply to this media type are parsed as if their rules were outside.
    media_type: Option<&'d str>,
    /// Where the stylesheet being parsed starts in `source`.
    stylesheet_start: usize,
    /// Whether to look for at-rules that kept at-rules would include.
    finds_at_rules: bool,
    /// Whether a rejected at-rule would be kept with the other kept at-rules: not `@charset` and
    /// not an empty conditional group rule.
    pub(crate) found_at_rule: bool,
}

impl<'d, 'i> RuleParser<'d, 'i> {
    #[inline]
    pub(crate) fn new(
        source: &'i str,
        declarations: &'d mut Vec<Declaration<'i>>,
        rules: &'d mut Vec<Rule<'i>>,
        spans: Option<&'d mut Vec<Span<'i>>>,
        media_type: Option<&'d str>,
    ) -> RuleParser<'d, 'i> {
        RuleParser {
            source,
            declarations,
            rules,
            spans,
            layers: Layers::new(),
            layer: 0,
            skipped: 0,
            has_layers: mentions_layer(source),
            media_type,
            stylesheet_start: 0,
            finds_at_rules: false,
            found_at_rule: false,
        }
    }

    /// Look for at-rules that kept at-rules would include in the stylesheets parsed next.
    pub(crate) fn find_at_rules(&mut self, enabled: bool) {
        self.finds_at_rules = enabled;
    }

    /// Note the rejected rule `rule`, which runs to the end of its block.
    fn note_rejected(&mut self, rule: &str) {
        if self.finds_at_rules
            && !self.found_at_rule
            && self.skipped == 0
            && rule.starts_with('@')
            && !is_dropped_at_rule(at_rule_text(rule))
        {
            self.found_at_rule = true;
        }
    }

    /// Parse the stylesheet starting at byte `start` of the source next.
    pub(crate) fn set_stylesheet_start(&mut self, start: usize) {
        self.stylesheet_start = start;
    }

    /// The offset in the source of a position in the stylesheet being parsed.
    fn source_offset(&self, position: cssparser::SourcePosition) -> usize {
        self.stylesheet_start.saturating_add(position.byte_index())
    }

    /// Prepare to parse `source` too, after or before the one given to `new`.
    pub(crate) fn add_source(&mut self, source: &str) {
        self.has_layers |= mentions_layer(source);
    }

    pub(crate) fn into_layers(self) -> Layers<'i> {
        self.layers
    }

    /// Keep `span` in the output, unless an enclosing conditional rule is kept as a whole.
    fn record(&mut self, span: Span<'i>) {
        if self.skipped == 0 {
            if let Some(spans) = &mut self.spans {
                spans.push(span);
            }
        }
    }

    /// Keep the rejected `@`-rule `rule` that ends at byte `end` of the source.
    fn record_at_rule(&mut self, rule: &'i str, end: usize) {
        if self.spans.is_some() && rule.starts_with('@') {
            let start = offset_in(self.source, rule);
            self.record(Span::AtRule {
                range: start..end,
                layer: self.layer,
            });
        }
    }
}

/// Whether `source` may contain `@layer`.
fn mentions_layer(source: &str) -> bool {
    memchr::memchr_iter(b'@', source.as_bytes()).any(|idx| {
        source
            .as_bytes()
            .get(idx.saturating_add(1)..idx.saturating_add(6))
            .is_some_and(|name| name.eq_ignore_ascii_case(b"layer"))
    })
}

fn offset_in(source: &str, slice: &str) -> usize {
    (slice.as_ptr() as usize).wrapping_sub(source.as_ptr() as usize)
}

fn range_in(source: &str, slice: &str) -> Range<usize> {
    let start = offset_in(source, slice);
    start..start.saturating_add(slice.len())
}

/// A stylesheet parsed once, stored as ranges of its source, whose rules every document reuses.
#[derive(Debug)]
pub(crate) struct ParsedStylesheet {
    declarations: Vec<ParsedDeclaration>,
    rules: Vec<ParsedRule>,
    /// In the order of [`Layers`].
    layers: Vec<ParsedLayer>,
    /// Empty unless requested at parse time.
    spans: Vec<ParsedSpan>,
    /// Whether the source contains `var(`.
    pub(crate) has_variables: bool,
    /// Whether the source has an at-rule that kept at-rules would include.
    pub(crate) has_at_rules: bool,
}

#[derive(Debug)]
struct ParsedDeclaration {
    name: PropertyName,
    value: Range<usize>,
}

/// A property name as written in the source, or unescaped when it has escapes.
#[derive(Debug)]
enum PropertyName {
    Source(Range<usize>),
    Unescaped(Box<str>),
}

#[derive(Debug)]
struct ParsedRule {
    selectors: Range<usize>,
    declarations: (usize, usize),
    layer: LayerId,
}

#[derive(Debug)]
struct ParsedLayer {
    parent: LayerId,
    name: Option<Range<usize>>,
}

/// A [`Span`] with source ranges and layer ids local to the stylesheet.
#[derive(Debug)]
enum ParsedSpan {
    AtRule {
        range: Range<usize>,
        layer: LayerId,
    },
    LayerStatement {
        start: usize,
        prelude: Range<usize>,
        layers: Vec<LayerId>,
    },
    LayerBlock {
        range: Range<usize>,
        prelude: Range<usize>,
        layer: LayerId,
        created: bool,
    },
}

impl ParsedStylesheet {
    pub(crate) fn parse(
        source: &str,
        media_type: Option<&str>,
        record_spans: bool,
    ) -> ParsedStylesheet {
        let mut declarations = Vec::new();
        let mut rules = Vec::new();
        let mut spans = Vec::new();
        let mut rule_parser = RuleParser::new(
            source,
            &mut declarations,
            &mut rules,
            record_spans.then_some(&mut spans),
            media_type,
        );
        rule_parser.find_at_rules(true);
        let mut parser = cssparser::Parser::new(source);
        let mut items = cssparser::StyleSheetParser::new(&mut parser, &mut rule_parser);
        collect_rules(&mut items);
        let has_at_rules = rule_parser.found_at_rule;
        let layers = rule_parser.into_layers();
        let source_range = source.as_bytes().as_ptr_range();
        ParsedStylesheet {
            declarations: declarations
                .iter()
                .map(|(name, value)| ParsedDeclaration {
                    name: if source_range.contains(&name.as_ptr()) {
                        PropertyName::Source(range_in(source, name))
                    } else {
                        PropertyName::Unescaped(Box::from(name.as_ref()))
                    },
                    value: range_in(source, value),
                })
                .collect(),
            rules: rules
                .iter()
                .map(|rule| ParsedRule {
                    selectors: range_in(source, rule.selectors),
                    declarations: rule.declarations,
                    layer: rule.layer,
                })
                .collect(),
            layers: layers
                .0
                .iter()
                .map(|layer| ParsedLayer {
                    parent: layer.parent,
                    name: layer.name.map(|name| range_in(source, name)),
                })
                .collect(),
            spans: spans
                .into_iter()
                .map(|span| match span {
                    Span::AtRule { range, layer } => ParsedSpan::AtRule { range, layer },
                    Span::LayerStatement {
                        start,
                        prelude,
                        layers,
                    } => ParsedSpan::LayerStatement {
                        start,
                        prelude: range_in(source, prelude),
                        layers,
                    },
                    Span::LayerBlock {
                        range,
                        prelude,
                        layer,
                        created,
                    } => ParsedSpan::LayerBlock {
                        range,
                        prelude: range_in(source, prelude),
                        layer,
                        created,
                    },
                })
                .collect(),
            has_variables: contains_var(source.as_bytes()),
            has_at_rules,
        }
    }

    /// Append the rules after `rules`, as if `source` followed the CSS they were parsed from.
    /// Layers join those of the same name in `layers`. Spans are appended to `spans`, with
    /// their ranges moved by `offset`, the position of `source` in the combined CSS.
    pub(crate) fn extend_into<'i>(
        &'i self,
        source: &'i str,
        declarations: &mut Vec<Declaration<'i>>,
        rules: &mut Vec<Rule<'i>>,
        layers: &mut Layers<'i>,
        spans: Option<(&mut Vec<Span<'i>>, usize)>,
    ) {
        let mut layer_ids: Vec<LayerId> = Vec::with_capacity(self.layers.len());
        // Whether the layer is new to `layers`.
        let mut new_layers: Vec<bool> = Vec::with_capacity(self.layers.len());
        for layer in &self.layers {
            let parent = layer_ids.get(layer.parent).copied().unwrap_or(0);
            let (id, new) = match &layer.name {
                Some(name) => layers.register(parent, &source[name.clone()]),
                // The root
                None if layer_ids.is_empty() => (0, false),
                None => (layers.push(parent, None), true),
            };
            layer_ids.push(id);
            new_layers.push(new);
        }
        if let Some((spans, offset)) = spans {
            let shift = |range: &Range<usize>| {
                range.start.saturating_add(offset)..range.end.saturating_add(offset)
            };
            spans.extend(self.spans.iter().map(|span| match span {
                ParsedSpan::AtRule { range, layer } => Span::AtRule {
                    range: shift(range),
                    layer: layer_ids[*layer],
                },
                ParsedSpan::LayerStatement {
                    start,
                    prelude,
                    layers,
                } => Span::LayerStatement {
                    start: start.saturating_add(offset),
                    prelude: &source[prelude.clone()],
                    layers: layers.iter().map(|&layer| layer_ids[layer]).collect(),
                },
                // A block creates its layer here only if no earlier CSS declared it.
                ParsedSpan::LayerBlock {
                    range,
                    prelude,
                    layer,
                    created,
                } => Span::LayerBlock {
                    range: shift(range),
                    prelude: &source[prelude.clone()],
                    layer: layer_ids[*layer],
                    created: *created && new_layers[*layer],
                },
            }));
        }
        let offset = declarations.len();
        declarations.extend(self.declarations.iter().map(|declaration| {
            let name = match &declaration.name {
                PropertyName::Source(range) => &source[range.clone()],
                PropertyName::Unescaped(name) => name.as_ref(),
            };
            (Name::from(name), &source[declaration.value.clone()])
        }));
        rules.extend(self.rules.iter().map(|rule| Rule {
            selectors: &source[rule.selectors.clone()],
            declarations: (
                rule.declarations.0.saturating_add(offset),
                rule.declarations.1.saturating_add(offset),
            ),
            layer: layer_ids[rule.layer],
        }));
    }
}

/// Drive `items` to the end, recording the spans of rejected `@`-rules.
pub(crate) fn collect_rules<'i>(
    items: &mut cssparser::StyleSheetParser<'i, '_, RuleParser<'_, 'i>>,
) {
    // A rejected rule's block stays pending until the parser moves on; skipping
    // whitespace consumes it, so the rule's span ends there.
    // The error carries the rule's start, past any whitespace and comments.
    let mut rejected = None;
    loop {
        if let Some((before, rule)) = rejected.take() {
            items.input.skip_whitespace();
            let end = items.parser.source_offset(items.input.position());
            let text = items.input.slice_from(before);
            items.parser.note_rejected(&text[offset_in(text, rule)..]);
            items.parser.record_at_rule(rule, end);
        }
        let before = items.input.position();
        match items.next() {
            None => break,
            Some(Ok(())) => {}
            Some(Err((_, rule, _))) => rejected = Some((before, rule)),
        }
    }
}

/// Whether two property names refer to the same property.
///
/// Property names are ASCII case-insensitive, except custom properties (`--name`).
#[inline]
pub(crate) fn is_same_property(left: &[u8], right: &[u8]) -> bool {
    if left.starts_with(b"--") {
        left == right
    } else {
        left.eq_ignore_ascii_case(right)
    }
}

/// The declaration value without its `!important` flag, or `None` if it has no such flag.
///
/// The flag is `!` and `important` (any ASCII case) as the last tokens, with optional
/// whitespace and comments around and between them.
pub(crate) fn strip_important(value: &str) -> Option<&str> {
    // Common spelling, with the flag at the top level
    if let Some(rest) = value.trim_ascii_end().strip_suffix("!important") {
        if is_closed_plain(rest) {
            return Some(rest.trim_ascii_end());
        }
    }
    // Most values have no `!`, skip tokenizing them
    if !value.as_bytes().contains(&b'!') {
        return None;
    }
    let mut parser = cssparser::Parser::new(value);
    loop {
        if let Token::Delim('!') = parser.next().ok()? {
            // `!` is one byte, so it starts right before the current position
            let bang = parser.position().byte_index().saturating_sub(1);
            let state = parser.state();
            if parser.expect_ident_matching("important").is_ok() && parser.is_exhausted() {
                return Some(value[..bang].trim_ascii_end());
            }
            parser.reset(&state);
        }
    }
}

/// Whether `value` has no strings, comments, escapes or brackets other than balanced
/// parentheses, so what follows it is at the top level.
fn is_closed_plain(value: &str) -> bool {
    let mut depth = 0usize;
    for byte in value.bytes() {
        match byte {
            b'"' | b'\'' | b'\\' | b'/' | b'[' | b']' | b'{' | b'}' => return false,
            b'(' => depth = depth.saturating_add(1),
            b')' => {
                let Some(outer) = depth.checked_sub(1) else {
                    return false;
                };
                depth = outer;
            }
            _ => {}
        }
    }
    depth == 0
}

/// Whether text written after `value` would be read as part of it: a string, comment, escape or
/// block left open by the end of the stylesheet.
pub(crate) fn runs_into_what_follows(value: &str) -> bool {
    if is_closed_plain(value) {
        return false;
    }
    let text = format!("{value};");
    let mut input = cssparser::Parser::new(&text);
    let _ = input.parse_until_before(cssparser::Delimiter::Semicolon, |rest| {
        while rest.next().is_ok() {}
        Ok::<_, cssparser::ParseError<()>>(())
    });
    input.position().byte_index() != value.len()
}

fn exhaust<'i>(input: &mut cssparser::Parser<'i>) -> &'i str {
    let start = input.position();
    while input.next().is_ok() {}
    input.slice_from(start)
}

/// Parser for qualified rules - a prelude + a simple {} block.
///
/// Usually these rules are a selector + list of declarations: `p { color: blue; font-size: 2px }`
impl<'i> cssparser::QualifiedRuleParser<'i> for RuleParser<'_, 'i> {
    type Prelude = &'i str;
    type QualifiedRule = ();
    type Error = ();

    fn parse_prelude(
        &mut self,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::Prelude, cssparser::ParseError<Self::Error>> {
        // Proceed with parsing until the end of the prelude.
        Ok(exhaust(input))
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _: &ParserState,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::QualifiedRule, cssparser::ParseError<Self::Error>> {
        if self.skipped > 0 {
            exhaust(input);
            return Ok(());
        }
        let declarations = parse_declarations_into(input, self.declarations);
        self.rules.push(Rule {
            selectors: prelude,
            declarations,
            layer: self.layer,
        });
        Ok(())
    }
}

/// Prelude of an `@layer` rule: its raw text and the layer names in it.
pub(crate) struct LayerPrelude<'i> {
    raw: &'i str,
    names: Vec<&'i str>,
}

pub(crate) enum AtRulePrelude<'i> {
    Layer(LayerPrelude<'i>),
    /// A conditional group rule, whose block is a rule list.
    Conditional,
    /// `@media` that applies to the target media type.
    MatchingMedia,
}

/// Whether any query of a media query list applies to `media_type`.
fn media_applies(input: &mut cssparser::Parser<'_>, media_type: &str) -> bool {
    let mut applies = false;
    loop {
        applies |= input
            .parse_until_before(cssparser::Delimiter::Comma, |query| {
                media_query_applies(query, media_type)
            })
            .unwrap_or(false);
        if input.next().is_err() {
            return applies;
        }
    }
}

/// Whether a `media` attribute applies to `media_type`; an empty one applies to all media.
pub(crate) fn media_attribute_applies(media: &str, media_type: &str) -> bool {
    if media.trim().is_empty() {
        return true;
    }
    media_applies(&mut cssparser::Parser::new(media), media_type)
}

/// `[ not | only ]? <media-type>`; a query with media features is an error, as there is no
/// viewport to evaluate it against.
fn media_query_applies(
    input: &mut cssparser::Parser<'_>,
    media_type: &str,
) -> Result<bool, cssparser::ParseError<()>> {
    let mut ident = input.expect_ident_cloned()?;
    let negated = ident.eq_ignore_ascii_case("not");
    if negated || ident.eq_ignore_ascii_case("only") {
        ident = input.expect_ident_cloned()?;
    }
    input.expect_exhausted()?;
    let matches = ident.eq_ignore_ascii_case(media_type) || ident.eq_ignore_ascii_case("all");
    Ok(matches != negated)
}

/// `<layer-name> = <ident> [ '.' <ident> ]*`, without whitespace.
fn parse_layer_name<'i>(
    input: &mut cssparser::Parser<'i>,
) -> Result<&'i str, cssparser::ParseError<()>> {
    input.skip_whitespace();
    let start = input.position();
    input.expect_ident()?;
    loop {
        let state = input.state();
        if !matches!(input.next_including_whitespace(), Ok(&Token::Delim('.'))) {
            input.reset(&state);
            break;
        }
        if !matches!(input.next_including_whitespace(), Ok(&Token::Ident(_))) {
            return Err(cssparser::ParseError::custom(()));
        }
    }
    let name = input.slice_from(start);
    input.expect_exhausted()?;
    Ok(name)
}

/// `@layer` rules are parsed. Conditional group rules are walked for the layers they declare
/// and then rejected like every other at-rule, as `style` attributes cannot hold them.
impl<'i> cssparser::AtRuleParser<'i> for RuleParser<'_, 'i> {
    type Prelude = AtRulePrelude<'i>;
    type AtRule = ();
    type Error = ();

    fn parse_prelude(
        &mut self,
        name: cssparser::CowRcStr<'i>,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::Prelude, cssparser::ParseError<Self::Error>> {
        if is_conditional(&name) {
            if let Some(media_type) = self.media_type {
                // `@media` nested in a kept at-rule stays inside it.
                if self.skipped == 0
                    && name.eq_ignore_ascii_case("media")
                    && media_applies(input, media_type)
                {
                    return Ok(AtRulePrelude::MatchingMedia);
                }
            }
            exhaust(input);
            return Ok(AtRulePrelude::Conditional);
        }
        if !name.eq_ignore_ascii_case("layer") {
            return Err(cssparser::ParseError::custom(()));
        }
        let start = input.position();
        let names = if input.is_exhausted() {
            Vec::new()
        } else {
            input.parse_comma_separated(parse_layer_name)?
        };
        Ok(AtRulePrelude::Layer(LayerPrelude {
            raw: input.slice_from(start),
            names,
        }))
    }

    fn rule_without_block(
        &mut self,
        prelude: Self::Prelude,
        start: &ParserState,
    ) -> Result<Self::AtRule, ()> {
        let AtRulePrelude::Layer(prelude) = prelude else {
            return Err(());
        };
        if prelude.names.is_empty() {
            return Err(());
        }
        let layers = prelude
            .names
            .iter()
            .map(|name| self.layers.register(self.layer, name).0)
            .collect();
        self.record(Span::LayerStatement {
            start: self.source_offset(start.position()),
            prelude: prelude.raw,
            layers,
        });
        Ok(())
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        start: &ParserState,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::AtRule, cssparser::ParseError<Self::Error>> {
        let prelude = match prelude {
            AtRulePrelude::Layer(prelude) => prelude,
            AtRulePrelude::MatchingMedia => {
                collect_rules(&mut cssparser::StyleSheetParser::new(input, self));
                return Ok(());
            }
            AtRulePrelude::Conditional if !self.has_layers => {
                return Err(cssparser::ParseError::custom(()));
            }
            AtRulePrelude::Conditional => {
                self.skipped = self.skipped.saturating_add(1);
                collect_rules(&mut cssparser::StyleSheetParser::new(input, self));
                self.skipped = self.skipped.saturating_sub(1);
                // Rejected so the caller keeps the whole rule verbatim.
                return Err(cssparser::ParseError::custom(()));
            }
        };
        let (layer, created) = match prelude.names.as_slice() {
            [] => (self.layers.push(self.layer, None), true),
            [name] => self.layers.register(self.layer, name),
            _ => return Err(cssparser::ParseError::custom(())),
        };
        let outer = std::mem::replace(&mut self.layer, layer);
        collect_rules(&mut cssparser::StyleSheetParser::new(input, self));
        self.layer = outer;
        self.record(Span::LayerBlock {
            range: self.source_offset(start.position())..self.source_offset(input.position()),
            prelude: prelude.raw,
            layer,
            created,
        });
        Ok(())
    }
}

/// Parse a declaration within {} block: `color: blue`
impl<'i> cssparser::DeclarationParser<'i> for CSSDeclarationListParser {
    type Declaration = Declaration<'i>;
    type Error = ();

    fn parse_value(
        &mut self,
        name: Name<'i>,
        input: &mut cssparser::Parser<'i>,
        _declaration_start: &ParserState,
    ) -> Result<Self::Declaration, cssparser::ParseError<Self::Error>> {
        Ok((name, exhaust(input)))
    }
}

/// Parsing for at-rules, e.g: `@charset "utf-8";`
/// Since they are can not be inlined we use the default implementation, that rejects all at-rules.
impl<'i> cssparser::AtRuleParser<'i> for CSSDeclarationListParser {
    type Prelude = String;
    type AtRule = Declaration<'i>;
    type Error = ();
}

impl<'i> cssparser::RuleBodyItemParser<'i, Declaration<'i>, ()> for CSSDeclarationListParser {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}

impl<'i> cssparser::QualifiedRuleParser<'i> for CSSDeclarationListParser {
    type Prelude = String;
    type QualifiedRule = Declaration<'i>;
    type Error = ();
}

/// A custom property registered with `@property`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegisteredProperty {
    pub(crate) name: String,
    /// `None` for the universal syntax `"*"` without `initial-value`.
    pub(crate) initial_value: Option<String>,
    pub(crate) inherits: bool,
}

/// Collect the valid top-level `@property` rules of `css` into `out`, in source order.
pub(crate) fn registered_properties(css: &str, out: &mut Vec<RegisteredProperty>) {
    let mentions_property = memchr::memchr_iter(b'@', css.as_bytes()).any(|idx| {
        css.as_bytes()
            .get(idx.saturating_add(1)..idx.saturating_add(9))
            .is_some_and(|name| name.eq_ignore_ascii_case(b"property"))
    });
    if !mentions_property {
        return;
    }
    let mut parser = cssparser::Parser::new(css);
    let mut registrations = PropertyRuleParser(out);
    for _ in cssparser::StyleSheetParser::new(&mut parser, &mut registrations) {}
}

struct PropertyRuleParser<'o>(&'o mut Vec<RegisteredProperty>);

impl<'i> cssparser::AtRuleParser<'i> for PropertyRuleParser<'_> {
    type Prelude = String;
    type AtRule = ();
    type Error = ();

    fn parse_prelude(
        &mut self,
        name: cssparser::CowRcStr<'i>,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::Prelude, cssparser::ParseError<Self::Error>> {
        if !name.eq_ignore_ascii_case("property") {
            return Err(cssparser::ParseError::custom(()));
        }
        let property = input.expect_ident()?.to_string();
        input.expect_exhausted()?;
        Ok(property)
    }

    fn parse_block(
        &mut self,
        name: Self::Prelude,
        _: &ParserState,
        input: &mut cssparser::Parser<'i>,
    ) -> Result<Self::AtRule, cssparser::ParseError<Self::Error>> {
        let mut syntax = None;
        let mut inherits = None;
        let mut initial_value = None;
        let mut declarations = CSSDeclarationListParser;
        for (descriptor, value) in
            cssparser::RuleBodyParser::new(input, &mut declarations).flatten()
        {
            let value = value.trim();
            if descriptor.eq_ignore_ascii_case("syntax") {
                syntax = value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'))
                    .or_else(|| {
                        value
                            .strip_prefix('\'')
                            .and_then(|value| value.strip_suffix('\''))
                    })
                    .map(str::trim);
            } else if descriptor.eq_ignore_ascii_case("inherits") {
                inherits = if value.eq_ignore_ascii_case("true") {
                    Some(true)
                } else if value.eq_ignore_ascii_case("false") {
                    Some(false)
                } else {
                    None
                };
            } else if descriptor.eq_ignore_ascii_case("initial-value") {
                initial_value = Some(value);
            }
        }
        let (Some(syntax), Some(inherits)) = (syntax, inherits) else {
            return Err(cssparser::ParseError::custom(()));
        };
        // The initial value is required unless the syntax is universal, and it cannot depend on
        // other properties.
        match initial_value {
            None if syntax != "*" => return Err(cssparser::ParseError::custom(())),
            Some(value) if contains_var(value.as_bytes()) => {
                return Err(cssparser::ParseError::custom(()));
            }
            _ => {}
        }
        self.0.push(RegisteredProperty {
            name,
            initial_value: initial_value.map(str::to_string),
            inherits,
        });
        Ok(())
    }
}

impl cssparser::QualifiedRuleParser<'_> for PropertyRuleParser<'_> {
    type Prelude = ();
    type QualifiedRule = ();
    type Error = ();
}

fn parse_declarations_into<'i>(
    input: &mut cssparser::Parser<'i>,
    declarations: &mut Vec<Declaration<'i>>,
) -> (usize, usize) {
    let mut parser = CSSDeclarationListParser;
    let parser = cssparser::RuleBodyParser::new(input, &mut parser);
    let start = declarations.len();
    for item in parser.flatten() {
        declarations.push(item);
    }
    (start, declarations.len())
}

/// `selector` without the pseudo-classes and pseudo-elements that depend on what the document
/// does not tell (`:hover`, `::before`, ...), so the rest matches every element `selector` can
/// match in any state. `None` if that cannot be decided from the text.
pub(crate) fn without_dynamic_pseudos(selector: &str) -> Option<Cow<'_, str>> {
    let bytes = selector.as_bytes();
    if bytes.contains(&b'&') {
        return None;
    }
    if !bytes.contains(&b':') {
        return Some(Cow::Borrowed(selector));
    }
    // Escapes, strings and comments may hide a `:`
    if bytes
        .iter()
        .any(|byte| matches!(byte, b'\\' | b'"' | b'\'' | b'/'))
    {
        return None;
    }
    let mut stripped = String::new();
    let mut copied = 0;
    let mut depth = 0usize;
    let mut idx = 0;
    while let Some(&byte) = bytes.get(idx) {
        idx = idx.saturating_add(1);
        match byte {
            b'(' | b'[' => depth = depth.saturating_add(1),
            b')' | b']' => depth = depth.saturating_sub(1),
            b':' => {
                let start = idx.saturating_sub(1);
                let is_element = bytes.get(idx) == Some(&b':');
                idx = idx.saturating_add(usize::from(is_element));
                let name = &bytes[idx..];
                let len = name
                    .iter()
                    .position(|&byte| {
                        !(byte.is_ascii_alphanumeric()
                            || matches!(byte, b'-' | b'_' | 0x80..=u8::MAX))
                    })
                    .unwrap_or(name.len());
                let name = &name[..len];
                idx = idx.saturating_add(len);
                // Functional pseudo-classes are left to the selector parser
                if bytes.get(idx) == Some(&b'(') {
                    continue;
                }
                if !is_element
                    && STATIC_PSEUDO_CLASSES
                        .iter()
                        .any(|known| name.eq_ignore_ascii_case(known))
                {
                    continue;
                }
                // Removing a nested one could narrow the match, e.g. inside `:not()`
                if depth > 0 || name.is_empty() {
                    return None;
                }
                stripped.push_str(&selector[copied..start]);
                copied = idx;
            }
            _ => {}
        }
    }
    if copied == 0 {
        return Some(Cow::Borrowed(selector));
    }
    stripped.push_str(&selector[copied..]);
    Some(Cow::Owned(stripped))
}

/// Pseudo-classes that depend only on the document.
const STATIC_PSEUDO_CLASSES: [&[u8]; 10] = [
    b"root",
    b"empty",
    b"first-child",
    b"last-child",
    b"only-child",
    b"first-of-type",
    b"last-of-type",
    b"only-of-type",
    b"link",
    b"any-link",
];

/// Whether `name` is a conditional group rule, whose block is a rule list.
fn is_conditional(name: &str) -> bool {
    cssparser::match_ignore_ascii_case! { name,
        "media" | "supports" | "container" | "document" | "-moz-document" => true,
        _ => false,
    }
}

/// The text of the `@`-rule at the start of `rule`, up to its closing `}` or `;`.
pub(crate) fn at_rule_text(rule: &str) -> &str {
    let mut input = cssparser::Parser::new(rule);
    loop {
        match input.next() {
            Ok(Token::Semicolon) => break,
            Ok(Token::CurlyBracketBlock) => {
                let _ = input.parse_nested_block(|block| {
                    exhaust(block);
                    Ok::<_, cssparser::ParseError<()>>(())
                });
                break;
            }
            Ok(_) => {}
            Err(_) => return rule,
        }
    }
    &rule[..input.position().byte_index()]
}

/// Whether the `@`-rule `rule` is left out of the output: `@charset`, or a conditional group
/// rule that holds only whitespace, comments and such empty rules.
pub(crate) fn is_dropped_at_rule(rule: &str) -> bool {
    let mut input = cssparser::Parser::new(rule);
    let conditional = match input.next() {
        Ok(Token::AtKeyword(name)) if name.eq_ignore_ascii_case("charset") => return true,
        Ok(Token::AtKeyword(name)) => is_conditional(name),
        _ => false,
    };
    conditional && has_empty_block(&mut input)
}

/// Whether `rule` is an `@import` rule.
pub(crate) fn is_import(rule: &str) -> bool {
    starts_with_at_keyword(rule, "import")
}

/// Whether `rule` is an `@layer` statement, such as `@layer a, b;`.
pub(crate) fn is_layer_statement(rule: &str) -> bool {
    starts_with_at_keyword(rule, "layer") && rule.ends_with(';')
}

fn starts_with_at_keyword(rule: &str, keyword: &str) -> bool {
    matches!(
        cssparser::Parser::new(rule).next(),
        Ok(Token::AtKeyword(name)) if name.eq_ignore_ascii_case(keyword)
    )
}

/// Whether the block after the prelude `input` is at holds only empty conditional group rules.
fn has_empty_block(input: &mut cssparser::Parser<'_>) -> bool {
    loop {
        match input.next() {
            Ok(Token::CurlyBracketBlock) => break,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    input
        .parse_nested_block(|block| {
            Ok::<_, cssparser::ParseError<()>>(loop {
                let conditional = match block.next() {
                    Err(_) => break true,
                    Ok(Token::AtKeyword(name)) => is_conditional(name),
                    Ok(_) => false,
                };
                if !conditional || !has_empty_block(block) {
                    break false;
                }
            })
        })
        .unwrap_or(false)
}

/// The kept `@`-rule `rule` without the style rules nested in its conditional group rules and
/// `@layer` blocks whose selectors are all `unused`, without the unused selectors of the other
/// rules, and without the blocks left empty. `None` if `rule` stays as it is.
pub(crate) fn remove_unused_rules(
    rule: &str,
    unused: &mut dyn FnMut(&str) -> bool,
) -> Option<String> {
    let mut remover = UnusedRuleRemover {
        source: rule,
        output: String::new(),
        copied: 0,
        unused,
        unterminated: false,
    };
    let kept = remover.walk(&mut cssparser::Parser::new(rule));
    if remover.unterminated || remover.copied == 0 {
        return None;
    }
    if !kept {
        return Some(String::new());
    }
    remover.output.push_str(&rule[remover.copied..]);
    Some(remover.output.trim().to_string())
}

struct UnusedRuleRemover<'i, 'u> {
    source: &'i str,
    output: String,
    /// End of the source text that is already written or removed.
    copied: usize,
    unused: &'u mut dyn FnMut(&str) -> bool,
    /// A group rule block has no closing brace.
    unterminated: bool,
}

impl<'i> UnusedRuleRemover<'i, '_> {
    /// Write `text` in place of `range` of the source.
    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.output.push_str(&self.source[self.copied..range.start]);
        self.output.push_str(text);
        self.copied = range.end;
    }

    /// Walk a rule list; whether any of its rules is kept.
    fn walk(&mut self, input: &mut cssparser::Parser<'i>) -> bool {
        let mut kept = false;
        loop {
            // A removed rule goes with the whitespace and comments before it
            let item_start = input.position().byte_index();
            input.skip_whitespace();
            let start = input.position().byte_index();
            let mut at_rule = None;
            let mut has_block = false;
            match input.next() {
                Err(_) => break,
                Ok(Token::AtKeyword(name)) => at_rule = Some(name.clone()),
                Ok(Token::CurlyBracketBlock) => has_block = true,
                Ok(_) => {}
            }
            let prelude_start = input.position().byte_index();
            while !has_block {
                match input.next() {
                    Ok(Token::CurlyBracketBlock) => has_block = true,
                    Ok(Token::Semicolon) if at_rule.is_some() => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            if !has_block {
                kept = true;
                continue;
            }
            // The position is right after `{`
            let prelude_end = input.position().byte_index().saturating_sub(1);
            let is_layer = at_rule
                .as_ref()
                .is_some_and(|name| name.eq_ignore_ascii_case("layer"));
            let is_group = is_layer || at_rule.as_deref().is_some_and(is_conditional);
            if is_group {
                // Changes inside the block are undone if no rule is left in it
                let (output_len, copied) = (self.output.len(), self.copied);
                let has_rules = input
                    .parse_nested_block(|block| {
                        let has_rules = self.walk(block);
                        let end = block.position().byte_index();
                        if self.source.as_bytes().get(end) != Some(&b'}') {
                            self.unterminated = true;
                        }
                        Ok::<_, cssparser::ParseError<()>>(has_rules)
                    })
                    .unwrap_or(true);
                if has_rules {
                    kept = true;
                    continue;
                }
                self.output.truncate(output_len);
                self.copied = copied;
                let end = input.position().byte_index();
                let name = self.source[prelude_start..prelude_end].trim();
                if is_layer && !name.is_empty() {
                    // The block may be the first to name the layer, which sets the layer order
                    self.replace(start..end, &format!("@layer {name};"));
                    kept = true;
                } else {
                    self.replace(item_start..end, "");
                }
                continue;
            }
            let _ = input.parse_nested_block(|block| {
                exhaust(block);
                Ok::<_, cssparser::ParseError<()>>(())
            });
            if at_rule.is_some() {
                kept = true;
                continue;
            }
            let selectors = &self.source[start..prelude_end];
            let mut used = Vec::new();
            let mut total = 0usize;
            for selector in split_selector_list(selectors) {
                total = total.saturating_add(1);
                if !(self.unused)(selector) {
                    used.push(selector.trim());
                }
            }
            if used.is_empty() {
                let end = input.position().byte_index();
                self.replace(item_start..end, "");
                continue;
            }
            kept = true;
            if used.len() < total {
                let end = start.saturating_add(selectors.trim_end().len());
                self.replace(start..end, &used.join(", "));
            }
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::{split_selector_list, top_level_comma, top_level_comma_scan};
    use test_case::test_case;

    #[test_case(".a", Some(".a"); "no pseudo")]
    #[test_case(".a:hover", Some(".a"); "state")]
    #[test_case(".a:HOVER.b:focus-visible > c", Some(".a.b > c"); "several")]
    #[test_case(".a::before", Some(".a"); "element")]
    #[test_case(".a:after", Some(".a"); "legacy element")]
    #[test_case(".a::first-child", Some(".a"); "static name as element")]
    #[test_case(".a:first-child:Link", Some(".a:first-child:Link"); "static")]
    #[test_case(".a:not(.b):hover", Some(".a:not(.b)"); "after functional")]
    #[test_case(".a:nth-child(2n+1)", Some(".a:nth-child(2n+1)"); "functional")]
    #[test_case(".a:not(:first-child)", Some(".a:not(:first-child)"); "nested static")]
    #[test_case(":hover", Some(""); "only state")]
    #[test_case(".a:hové", Some(".a"); "non-ASCII name")]
    #[test_case(".a:not(:hover)", None; "nested state")]
    #[test_case("[xlink:href]", None; "in attribute")]
    #[test_case(".a:", None; "no name")]
    #[test_case(r".a\:b:hover", None; "escape")]
    #[test_case(r#"[a=":"]"#, None; "string")]
    #[test_case(".a/**/:hover", None; "comment")]
    #[test_case("& .a", None; "nesting selector")]
    fn without_dynamic_pseudos(selector: &str, expected: Option<&str>) {
        assert_eq!(
            super::without_dynamic_pseudos(selector).as_deref(),
            expected
        );
    }

    fn remove_unused(rule: &str) -> Option<String> {
        super::remove_unused_rules(rule, &mut |selector| selector.contains("unused"))
    }

    #[test_case("@media print { a { b: c } }"; "nothing unused")]
    #[test_case("@font-face { unused: c }"; "not a group rule")]
    #[test_case("@unknown { unused { b: c } }"; "unknown rule")]
    #[test_case("@media print { a { unused { b: c } } }"; "rule nested in a style rule")]
    #[test_case("@media print { unused { b: c }"; "unterminated block")]
    #[test_case("@media print { @supports (a: b) { unused { b: c } }"; "unterminated outer block")]
    #[test_case("@media print { unused { b: c"; "unterminated rule")]
    #[test_case("@media print { unused"; "no block")]
    #[test_case("@media print"; "no group block")]
    fn remove_unused_rules_unchanged(rule: &str) {
        assert_eq!(remove_unused(rule), None);
    }

    #[test_case("@media print { unused { b: c } }", ""; "single rule")]
    #[test_case("@media (a:not(b)) { unused:not(a, b) { b: c } d:is(e, f) { b: c } }", "@media (a:not(b)) { d:is(e, f) { b: c } }"; "blocks in preludes")]
    #[test_case("@media print { unused { b: c } @import 'a'; }", "@media print { @import 'a'; }"; "statement")]
    #[test_case("@media print { unused { b: c } ; a { b: c } }", "@media print { ; a { b: c } }"; "stray semicolon")]
    #[test_case("@media print{unused{b:c}a{b:c}}", "@media print{a{b:c}}"; "no whitespace")]
    #[test_case("@media print { a,unused,\n b { b: c } }", "@media print { a, b { b: c } }"; "selector list")]
    #[test_case(r"@l\61yer x { unused { b: c } }", "@layer x;"; "escaped name")]
    fn remove_unused_rules(rule: &str, expected: &str) {
        assert_eq!(remove_unused(rule).as_deref(), Some(expected));
    }

    #[test_case("a, b", Some(1); "plain")]
    #[test_case("a/b, c", Some(3); "slash without comment")]
    #[test_case("a/, b", Some(2); "slash before comma")]
    #[test_case("a*/, b", Some(3); "comment end without start")]
    #[test_case(r"a\,b, c", Some(4); "escaped comma")]
    #[test_case(r#"[x=","], p"#, Some(7); "comma in attribute")]
    #[test_case(":not(a, b), c", Some(10); "comma in parentheses")]
    #[test_case("a), b", Some(2); "unbalanced closing")]
    #[test_case(r#""a,b", c"#, Some(5); "comma in string")]
    #[test_case("'a,b', c", Some(5); "comma in single-quoted string")]
    #[test_case("/* , */ a, b", Some(9); "comma in comment")]
    #[test_case("a,", Some(1); "trailing")]
    #[test_case(",a", Some(0); "leading")]
    #[test_case("", None; "empty")]
    #[test_case("a b", None; "no comma")]
    #[test_case("(a, b", None; "unclosed parenthesis")]
    #[test_case("é, b", Some(2); "unicode before comma")]
    #[test_case("é(, b", None; "unicode before parenthesis")]
    fn comma(list: &str, expected: Option<usize>) {
        assert_eq!(top_level_comma_scan(list), expected);
        assert_eq!(top_level_comma(list), expected);
    }

    #[test_case("h1, h2", &["h1", " h2"]; "plain list")]
    #[test_case("h1", &["h1"]; "single")]
    #[test_case("", &[""]; "empty")]
    #[test_case("h1,", &["h1", ""]; "trailing comma")]
    #[test_case(".x:not(.a, .b), p", &[".x:not(.a, .b)", " p"]; "inside parentheses")]
    #[test_case(":is(a, :not(b, c)), d", &[":is(a, :not(b, c))", " d"]; "nested parentheses")]
    #[test_case(r#"[title="a,b"], p"#, &[r#"[title="a,b"]"#, " p"]; "double-quoted string")]
    #[test_case("[title='a,b'], p", &["[title='a,b']", " p"]; "single-quoted string")]
    #[test_case(r#"[title="a'b,c"], p"#, &[r#"[title="a'b,c"]"#, " p"]; "other quote in string")]
    #[test_case(r#"[title="("], p"#, &[r#"[title="("]"#, " p"]; "parenthesis in string")]
    #[test_case(r#"[title="a\",b"], p"#, &[r#"[title="a\",b"]"#, " p"]; "escaped quote")]
    #[test_case(r".a\,b, p", &[r".a\,b", " p"]; "escaped comma")]
    #[test_case(r".a\(, p", &[r".a\(", " p"]; "escaped parenthesis")]
    #[test_case(".é\\é, p", &[".é\\é", " p"]; "escaped non-ASCII")]
    #[test_case("h1 /* a, b */, h2", &["h1 /* a, b */", " h2"]; "comment")]
    #[test_case("h1, /* a, b", &["h1", " /* a, b"]; "unterminated comment")]
    fn split(list: &str, expected: &[&str]) {
        assert_eq!(split_selector_list(list).collect::<Vec<_>>(), expected);
    }

    #[test_case("red !important", Some("red"); "plain")]
    #[test_case("red!important  ", Some("red"); "no spaces")]
    #[test_case("!important", Some(""); "flag only")]
    #[test_case("red !IMPORTANT", Some("red"); "uppercase")]
    #[test_case("red ! /* c */ Important /* d */", Some("red"); "comments")]
    #[test_case("rgb(0, 0, 0) !important", Some("rgb(0, 0, 0)"); "after function")]
    #[test_case(r#""a" !important"#, Some(r#""a""#); "after string")]
    #[test_case("red", None; "no flag")]
    #[test_case("important", None; "no bang")]
    #[test_case("red !important blue", None; "not last")]
    #[test_case(r"red \!important", None; "escaped bang")]
    #[test_case(r#""a !important""#, None; "inside string")]
    #[test_case("red /* !important */", None; "inside comment")]
    #[test_case("rgb(0 !important", None; "inside unclosed function")]
    #[test_case("var(--a, rgb(0 0 0)) !important", Some("var(--a, rgb(0 0 0))"); "after nested functions")]
    #[test_case("a) (b !important", None; "inside block after stray parenthesis")]
    #[test_case("[a !important", None; "inside unclosed bracket")]
    #[test_case("red !importantx", None; "longer ident")]
    fn strip_important(value: &str, expected: Option<&str>) {
        assert_eq!(super::strip_important(value), expected);
    }
}
