//! Template code hidden from the HTML parser and written back as is.
// Offsets never exceed the input length
#![allow(clippy::arithmetic_side_effects)]
use memchr::{
    memchr, memchr2, memchr2_iter, memchr3,
    memmem::{self, Finder},
};
use std::{cmp::Reverse, fmt, ops::Range, str::FromStr};

/// Template syntax whose code is kept as written.
///
/// The HTML parser moves text out of tables and reads `<` as the start of a tag, which breaks
/// template code such as a loop around table rows. Code in the listed syntaxes is kept in place
/// and written back unchanged.
///
/// A block runs from an opening delimiter to the nearest closing one. A block that contains its
/// own opening delimiter is left as text, as these blocks do not nest.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TemplateSyntax {
    /// Handlebars and Mustache: `{{ }}`, `{{{ }}}` and `{{!-- --}}`.
    Handlebars,
    /// Jinja, Django, Nunjucks, Twig and Liquid: `{{ }}`, `{% %}` and `{# #}`.
    Jinja,
    /// ERB and EJS: `<% %>`, including `<%= %>` and `<%- -%>`.
    Erb,
    /// PHP: `<?php ?>` and `<?= ?>`.
    Php,
    /// Blade: `{{ }}`, `{!! !!}` and `{{-- --}}`.
    Blade,
    /// FreeMarker: `<#...>`, `</#...>`, `<@...>`, `</@...>` and `${ }`.
    #[allow(clippy::doc_markdown)]
    Freemarker,
    /// Code from `start` to the nearest `end`. Empty delimiters match nothing.
    Custom {
        /// Opening delimiter.
        start: String,
        /// Closing delimiter.
        end: String,
    },
}

impl TemplateSyntax {
    /// Code from `start` to the nearest `end`, such as `{` and `}` for Smarty.
    #[must_use]
    pub fn custom(start: impl Into<String>, end: impl Into<String>) -> Self {
        TemplateSyntax::Custom {
            start: start.into(),
            end: end.into(),
        }
    }

    fn delimiters(&self) -> Vec<(&str, &str)> {
        match self {
            TemplateSyntax::Handlebars => vec![("{{!--", "--}}"), ("{{{", "}}}"), ("{{", "}}")],
            TemplateSyntax::Jinja => vec![("{{", "}}"), ("{%", "%}"), ("{#", "#}")],
            TemplateSyntax::Erb => vec![("<%", "%>")],
            TemplateSyntax::Php => vec![("<?php", "?>"), ("<?=", "?>")],
            TemplateSyntax::Blade => vec![("{{--", "--}}"), ("{!!", "!!}"), ("{{", "}}")],
            TemplateSyntax::Freemarker => vec![
                ("<#", ">"),
                ("</#", ">"),
                ("<@", ">"),
                ("</@", ">"),
                ("${", "}"),
            ],
            TemplateSyntax::Custom { start, end } => vec![(start, end)],
        }
    }
}

/// Error for a template syntax name that is not one of the presets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseTemplateSyntaxError(String);

impl fmt::Display for ParseTemplateSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown template syntax `{}`, expected one of: handlebars, jinja, erb, php, blade, freemarker",
            self.0
        )
    }
}

impl std::error::Error for ParseTemplateSyntaxError {}

impl FromStr for TemplateSyntax {
    type Err = ParseTemplateSyntaxError;

    /// Parse a preset name, such as `jinja`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "handlebars" => Ok(TemplateSyntax::Handlebars),
            "jinja" => Ok(TemplateSyntax::Jinja),
            "erb" => Ok(TemplateSyntax::Erb),
            "php" => Ok(TemplateSyntax::Php),
            "blade" => Ok(TemplateSyntax::Blade),
            "freemarker" => Ok(TemplateSyntax::Freemarker),
            _ => Err(ParseTemplateSyntaxError(name.to_string())),
        }
    }
}

struct Pair {
    open: Box<[u8]>,
    close: Box<[u8]>,
    open_finder: Finder<'static>,
    close_finder: Finder<'static>,
}

/// Delimiter pairs of the configured template syntaxes.
pub(crate) struct TemplateDelimiters {
    /// Longest opener first, so `{{{` wins over `{{` at the same position.
    pairs: Vec<Pair>,
    /// Bytes that may start a block or markup.
    starts: Vec<u8>,
    /// Whether a byte starts any opener.
    opens_with: [bool; 256],
    /// Openers that no other opener starts with: the input has a block only if it has one of these.
    probes: Vec<Finder<'static>>,
}

impl TemplateDelimiters {
    /// `None` when no syntax has a usable delimiter pair.
    pub(crate) fn new(syntaxes: &[TemplateSyntax]) -> Option<TemplateDelimiters> {
        let mut pairs: Vec<Pair> = Vec::new();
        for syntax in syntaxes {
            for (open, close) in syntax.delimiters() {
                if open.is_empty()
                    || close.is_empty()
                    || pairs.iter().any(|pair| {
                        *pair.open == *open.as_bytes() && *pair.close == *close.as_bytes()
                    })
                {
                    continue;
                }
                pairs.push(Pair {
                    open: open.as_bytes().into(),
                    close: close.as_bytes().into(),
                    open_finder: Finder::new(open.as_bytes()).into_owned(),
                    close_finder: Finder::new(close.as_bytes()).into_owned(),
                });
            }
        }
        if pairs.is_empty() {
            return None;
        }
        pairs.sort_by_key(|pair| Reverse(pair.open.len()));
        let mut starts = vec![b'<'];
        let mut opens_with = [false; 256];
        for pair in &pairs {
            if !starts.contains(&pair.open[0]) {
                starts.push(pair.open[0]);
            }
            opens_with[usize::from(pair.open[0])] = true;
        }
        let mut probes: Vec<Finder<'static>> = Vec::new();
        for pair in pairs.iter().rev() {
            if !probes
                .iter()
                .any(|probe| pair.open.starts_with(probe.needle()))
            {
                probes.push(pair.open_finder.clone());
            }
        }
        Some(TemplateDelimiters {
            pairs,
            starts,
            opens_with,
            probes,
        })
    }

    /// Template blocks in `text`, such as the content of a `<style>` tag.
    pub(crate) fn blocks_in(&self, text: &str) -> Vec<Range<usize>> {
        let mut blocks = Vec::new();
        Scanner::new(text.as_bytes(), self).find_text_blocks(0..text.len(), &mut blocks);
        blocks.into_iter().map(|block| block.range).collect()
    }
}

/// Template blocks of the input, written back in place of their placeholders.
#[derive(Debug)]
pub(crate) struct Templates {
    /// Prefix of every placeholder; absent from the input, so no user content equals one.
    prefix: char,
    blocks: Vec<Box<str>>,
    /// Where each block sits, which decides the text around its placeholder.
    positions: Vec<Position>,
    /// Blocks between attributes that hold attributes the serializer may write itself.
    hidden: Vec<(usize, HiddenAttributes)>,
    /// Whether any block sits inside a tag, between attributes or as a value.
    in_tags: bool,
}

impl Templates {
    pub(crate) fn in_tags(&self) -> bool {
        self.in_tags
    }

    /// Split `text` around its first placeholder: the text before it, its block, and the rest.
    /// Placeholders show up in text and attribute values where the parser reads the input
    /// differently from the scanner, so the text that came with each kind goes too.
    #[inline]
    pub(crate) fn split_text<'t>(&'t self, text: &'t str) -> Option<(&'t str, &'t str, &'t str)> {
        let mut lead = [0; 4];
        self.prefix.encode_utf8(&mut lead);
        // Most text holds no placeholder
        memchr(lead[0], text.as_bytes())?;
        self.split_at_placeholder(text)
    }

    fn split_at_placeholder<'t>(&'t self, text: &'t str) -> Option<(&'t str, &'t str, &'t str)> {
        let start = text.find(self.prefix)?;
        let index_start = start + self.prefix.len_utf8();
        let index_end = text[index_start..]
            .bytes()
            .position(|byte| !byte.is_ascii_digit())
            .map_or(text.len(), |offset| index_start + offset);
        let index = text[index_start..index_end].parse::<usize>().ok()?;
        let block = self.blocks.get(index)?;
        let before = &text[..start];
        let rest = &text[index_end..];
        let (before, after) = match self.positions[index] {
            Position::Text => (
                before.strip_suffix("<!--").unwrap_or(before),
                rest.strip_prefix("-->").unwrap_or(rest),
            ),
            Position::PlainText => (before, rest.strip_prefix(self.prefix).unwrap_or(rest)),
            Position::Attribute => (
                before.strip_suffix(' ').unwrap_or(before),
                rest.strip_prefix(' ').unwrap_or(rest),
            ),
            Position::Value => (before, rest.strip_prefix(' ').unwrap_or(rest)),
        };
        Some((before, block, after))
    }

    /// The block a placeholder stands for, such as an attribute name or a comment.
    pub(crate) fn block(&self, placeholder: &str) -> Option<&str> {
        self.blocks
            .get(self.index(placeholder)?)
            .map(|block| &**block)
    }

    /// Attributes inside the block an attribute name placeholder stands for.
    pub(crate) fn hidden(&self, placeholder: &str) -> Option<HiddenAttributes> {
        let index = self.index(placeholder)?;
        // Ordered by block, as blocks are masked in order
        let found = self
            .hidden
            .binary_search_by_key(&index, |(block, _)| *block)
            .ok()?;
        Some(self.hidden[found].1)
    }

    fn index(&self, placeholder: &str) -> Option<usize> {
        placeholder.strip_prefix(self.prefix)?.parse().ok()
    }
}

/// Input with each template block replaced by a placeholder.
pub(crate) struct Masked {
    pub(crate) html: String,
    pub(crate) templates: Templates,
}

/// Where a block sits, which decides the placeholder that stands for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Position {
    /// Text content: a comment, which the parser neither moves nor escapes.
    Text,
    /// Between attributes: an attribute name.
    Attribute,
    /// An attribute value: unquoted, or with its quotes when the template code contains them.
    Value,
    /// Text where the parser keeps text in place but not comments: `<title>`, `<textarea>`,
    /// CDATA, after `</body>`, and next to text before the body. The placeholder is text closed
    /// by the prefix.
    PlainText,
}

struct Block {
    range: Range<usize>,
    position: Position,
    hidden: HiddenAttributes,
}

/// Attributes that the parser does not see because they sit inside kept template code.
#[derive(Clone, Copy, Default, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct HiddenAttributes {
    pub(crate) style: bool,
    pub(crate) width: bool,
    pub(crate) height: bool,
    pub(crate) bgcolor: bool,
    pub(crate) align: bool,
    pub(crate) valign: bool,
    pub(crate) cellspacing: bool,
    pub(crate) border: bool,
}

impl HiddenAttributes {
    /// Whether the serializer may write an attribute with this name itself.
    fn is_generated(name: &[u8]) -> bool {
        HiddenAttributes::default().flag(name).is_some()
    }

    /// The flag of a name the serializer may write itself.
    fn flag(&mut self, name: &[u8]) -> Option<&mut bool> {
        [
            (b"style".as_slice(), &mut self.style),
            (b"width", &mut self.width),
            (b"height", &mut self.height),
            (b"bgcolor", &mut self.bgcolor),
            (b"align", &mut self.align),
            (b"valign", &mut self.valign),
            (b"cellspacing", &mut self.cellspacing),
            (b"border", &mut self.border),
        ]
        .into_iter()
        .find(|(generated, _)| name.eq_ignore_ascii_case(generated))
        .map(|(_, flag)| flag)
    }

    fn add(&mut self, name: &[u8]) {
        if let Some(flag) = self.flag(name) {
            *flag = true;
        }
    }

    fn any(self) -> bool {
        self.style
            || self.width
            || self.height
            || self.bgcolor
            || self.align
            || self.valign
            || self.cellspacing
            || self.border
    }

    pub(crate) fn merge(&mut self, other: HiddenAttributes) {
        self.style |= other.style;
        self.width |= other.width;
        self.height |= other.height;
        self.bgcolor |= other.bgcolor;
        self.align |= other.align;
        self.valign |= other.valign;
        self.cellspacing |= other.cellspacing;
        self.border |= other.border;
    }
}

/// A start or end tag the scanner skipped.
struct Tag<'h> {
    name: &'h [u8],
    /// Position after its `>`.
    end: usize,
    /// Whether it ends with `/>`, which leaves `<svg>` and `<math>` without content.
    self_closing: bool,
}

/// An attribute of a tag, with the bytes from its name to the end of its value.
struct Attribute {
    range: Range<usize>,
    /// Whether it is kept as written, so the parser does not see it.
    kept: bool,
}

/// Replace template blocks with placeholders. `None` when there are none.
pub(crate) fn mask(html: &str, delimiters: &TemplateDelimiters) -> Option<Masked> {
    let bytes = html.as_bytes();
    if !delimiters
        .probes
        .iter()
        .any(|probe| probe.find(bytes).is_some())
    {
        return None;
    }
    let blocks = Scanner::new(bytes, delimiters).find_blocks();
    if blocks.is_empty() {
        return None;
    }
    let prefix = unique_prefix(html)?;
    let mut masked = String::with_capacity(html.len() + blocks.len() * 16);
    let mut originals = Vec::with_capacity(blocks.len());
    let mut positions = Vec::with_capacity(blocks.len());
    let mut hidden = Vec::new();
    let mut last = 0;
    for (index, block) in blocks.iter().enumerate() {
        masked.push_str(&html[last..block.range.start]);
        match block.position {
            Position::Text => {
                masked.push_str("<!--");
                push_placeholder(&mut masked, prefix, index);
                masked.push_str("-->");
            }
            Position::PlainText => {
                push_placeholder(&mut masked, prefix, index);
                masked.push(prefix);
            }
            Position::Attribute => {
                masked.push(' ');
                push_placeholder(&mut masked, prefix, index);
                masked.push(' ');
            }
            Position::Value => {
                push_placeholder(&mut masked, prefix, index);
                masked.push(' ');
            }
        }
        originals.push(html[block.range.clone()].into());
        positions.push(block.position);
        if block.hidden.any() {
            hidden.push((index, block.hidden));
        }
        last = block.range.end;
    }
    masked.push_str(&html[last..]);
    Some(Masked {
        html: masked,
        templates: Templates {
            prefix,
            blocks: originals,
            positions,
            hidden,
            in_tags: blocks
                .iter()
                .any(|block| matches!(block.position, Position::Attribute | Position::Value)),
        },
    })
}

fn push_placeholder(out: &mut String, prefix: char, index: usize) {
    use std::fmt::Write;
    out.push(prefix);
    write!(out, "{index}").expect("Writing to a String never fails");
}

/// A private-use character the input neither holds nor writes as a numeric character reference.
/// One character keeps placeholders short, and it has no case, so it survives the parser
/// lowercasing attribute names.
fn unique_prefix(html: &str) -> Option<char> {
    const FIRST: u32 = 0xE000;
    const LAST: u32 = 0xF8FF;
    let bytes = html.as_bytes();
    let mut used = [false; (LAST - FIRST + 1) as usize];
    let mut mark = |code: u32| {
        if (FIRST..=LAST).contains(&code) {
            used[(code - FIRST) as usize] = true;
        }
    };
    // Every private-use character is three bytes long and starts with one of these
    for at in memchr2_iter(0xEE, 0xEF, bytes) {
        // Valid UTF-8 has both continuation bytes after a lead byte
        mark(
            u32::from(bytes[at] & 0x0F) << 12
                | u32::from(bytes[at + 1] & 0x3F) << 6
                | u32::from(bytes[at + 2] & 0x3F),
        );
    }
    for at in memmem::find_iter(bytes, b"&#") {
        mark(numeric_reference(&bytes[at + 2..]));
    }
    (FIRST..=LAST)
        .find(|code| !used[(code - FIRST) as usize])
        .and_then(char::from_u32)
}

/// The code point of a numeric character reference after its `&#`, with or without `;`.
fn numeric_reference(bytes: &[u8]) -> u32 {
    let (radix, digits) = match bytes.first() {
        Some(b'x' | b'X') => (16, &bytes[1..]),
        _ => (10, bytes),
    };
    let mut code: u32 = 0;
    for &byte in digits {
        let Some(digit) = char::from(byte).to_digit(radix) else {
            break;
        };
        code = code.saturating_mul(radix).saturating_add(digit);
    }
    code
}

/// Elements whose content the tokenizer reads as text up to the matching end tag.
const RAW_TEXT_ELEMENTS: [&[u8]; 10] = [
    b"title",
    b"textarea",
    b"style",
    b"script",
    b"xmp",
    b"iframe",
    b"noembed",
    b"noframes",
    b"noscript",
    b"plaintext",
];

/// Elements the parser puts into `<head>`, or that do not start the body.
const HEAD_ELEMENTS: [&[u8]; 13] = [
    b"html",
    b"head",
    b"base",
    b"basefont",
    b"bgsound",
    b"link",
    b"meta",
    b"noframes",
    b"noscript",
    b"script",
    b"style",
    b"template",
    b"title",
];

/// An open `<table>` and what is open inside it.
#[derive(Default)]
struct Table {
    cell: Option<TableCell>,
    section: Option<TableSection>,
    /// Open `<template>` elements inside it.
    templates: usize,
    /// Number of open `<svg>` and `<math>` elements when it opened.
    foreign_depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableCell {
    Data,
    Caption,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableSection {
    Head,
    Body,
    Foot,
}

impl TableSection {
    fn from_name(name: &[u8]) -> Option<Self> {
        if name.eq_ignore_ascii_case(b"thead") {
            Some(TableSection::Head)
        } else if name.eq_ignore_ascii_case(b"tbody") {
            Some(TableSection::Body)
        } else if name.eq_ignore_ascii_case(b"tfoot") {
            Some(TableSection::Foot)
        } else {
            None
        }
    }
}

impl Table {
    /// Track the start tag `name` inside this table.
    fn enter(&mut self, name: &[u8]) {
        if name.eq_ignore_ascii_case(b"td") || name.eq_ignore_ascii_case(b"th") {
            self.cell = Some(TableCell::Data);
            self.section.get_or_insert(TableSection::Body);
        } else if name.eq_ignore_ascii_case(b"caption") {
            self.cell = Some(TableCell::Caption);
        } else if name.eq_ignore_ascii_case(b"tr") {
            self.cell = None;
            self.section.get_or_insert(TableSection::Body);
        } else if let Some(section) = TableSection::from_name(name) {
            self.cell = None;
            self.section = Some(section);
        } else if name.eq_ignore_ascii_case(b"colgroup") || name.eq_ignore_ascii_case(b"col") {
            self.cell = None;
            self.section = None;
        } else if name.eq_ignore_ascii_case(b"template") {
            self.templates += 1;
        }
    }

    /// Track the end tag `name` inside this table. The parser ignores end tags of elements
    /// that are not open.
    fn leave(&mut self, name: &[u8]) {
        let closes = match self.cell {
            Some(TableCell::Data) => {
                name.eq_ignore_ascii_case(b"td")
                    || name.eq_ignore_ascii_case(b"th")
                    || name.eq_ignore_ascii_case(b"tr")
                    || TableSection::from_name(name)
                        .is_some_and(|section| self.section == Some(section))
            }
            Some(TableCell::Caption) => name.eq_ignore_ascii_case(b"caption"),
            None => false,
        };
        if closes {
            self.cell = None;
        }
    }
}

/// Open `<svg>` and `<math>` elements tracked at most.
const MAX_TRACKED_NESTING: usize = 64;

/// Elements inside `<svg>` whose content follows HTML rules.
const SVG_INTEGRATION_POINTS: [&[u8]; 3] = [b"foreignObject", b"desc", b"title"];

/// Elements inside `<math>` whose content follows HTML rules.
const MATHML_INTEGRATION_POINTS: [&[u8]; 5] = [b"mi", b"mo", b"mn", b"ms", b"mtext"];

/// HTML start tags that close open `<svg>` and `<math>` elements.
const HTML_BREAKOUT_ELEMENTS: [&[u8]; 44] = [
    b"b",
    b"big",
    b"blockquote",
    b"body",
    b"br",
    b"center",
    b"code",
    b"dd",
    b"div",
    b"dl",
    b"dt",
    b"em",
    b"embed",
    b"h1",
    b"h2",
    b"h3",
    b"h4",
    b"h5",
    b"h6",
    b"head",
    b"hr",
    b"i",
    b"img",
    b"li",
    b"listing",
    b"menu",
    b"meta",
    b"nobr",
    b"ol",
    b"p",
    b"pre",
    b"ruby",
    b"s",
    b"small",
    b"span",
    b"strong",
    b"strike",
    b"sub",
    b"sup",
    b"table",
    b"tt",
    b"u",
    b"ul",
    b"var",
];

/// Where the next closer of a pair is, from some position on.
#[derive(Clone, Copy)]
enum Closer {
    Unknown,
    /// The first closer at or after any position up to this start.
    At(usize),
    /// No closer at or after this position.
    MissingFrom(usize),
}

struct Scanner<'h> {
    bytes: &'h [u8],
    delimiters: &'h TemplateDelimiters,
    /// Cached closer lookups per pair, so repeated unterminated openers do not rescan the input.
    closers: Vec<Closer>,
    /// Names of the current tag's attributes that the serializer writes itself.
    generated_names: Vec<Range<usize>>,
    /// Whether `</body>` or `</html>` was seen outside a table, which the parser would ignore.
    after_body: bool,
    /// Whether body content started: an element that does not belong to `<head>`, or text.
    body_started: bool,
    /// Index of the first block after `</head>`, until the body starts.
    after_head: Option<usize>,
    /// Open `<template>` elements, whose content stays inside them.
    open_templates: usize,
    /// Open `<table>` elements.
    tables: Vec<Table>,
    /// Open `<svg>` and `<math>` elements, and the elements inside them where HTML rules apply.
    foreign: Vec<NamespaceSwitch<'h>>,
}

/// An open element that switches between `<svg>` or `<math>` rules and HTML rules.
struct NamespaceSwitch<'h> {
    name: &'h [u8],
    /// Whether its content follows `<svg>` or `<math>` rules, which have no raw text elements.
    foreign: bool,
    /// Whether it is inside `<svg>` rather than `<math>`.
    svg: bool,
}

impl<'h> Scanner<'h> {
    fn new(bytes: &'h [u8], delimiters: &'h TemplateDelimiters) -> Self {
        Scanner {
            bytes,
            delimiters,
            closers: vec![Closer::Unknown; delimiters.pairs.len()],
            generated_names: Vec::new(),
            after_body: false,
            body_started: false,
            after_head: None,
            open_templates: 0,
            tables: Vec::new(),
            foreign: Vec::new(),
        }
    }

    /// Template blocks outside comments and raw text, in source order.
    fn find_blocks(&mut self) -> Vec<Block> {
        let mut blocks: Vec<Block> = Vec::new();
        let mut pos = 0;
        while let Some(at) = self.next_start(pos) {
            if let Some(end) = self.block_at(at) {
                // Blocks apart only by whitespace share one placeholder, which the parser reads
                // faster than several placeholders and the whitespace between them
                // Before the body, the parser moves text into `<body>` but not comments, so
                // template code next to text goes with that text. After `</body>`, the parser
                // moves comments but keeps text in place.
                let before_body = !self.body_started && self.open_templates == 0;
                match blocks.last_mut() {
                    Some(last)
                        if last.position == Position::Text
                            && self.bytes[last.range.end..at]
                                .iter()
                                .all(|byte| is_whitespace(*byte)) =>
                    {
                        last.range.end = end;
                        if before_body && self.text_after(end) {
                            last.position = Position::PlainText;
                            self.body_started = true;
                        }
                    }
                    _ => {
                        let next_to_text =
                            before_body && (self.text_before(at) || self.text_after(end));
                        self.body_started |= next_to_text;
                        let plain = (self.after_body && self.open_templates == 0) || next_to_text;
                        blocks.push(Block {
                            range: at..end,
                            position: if plain {
                                Position::PlainText
                            } else {
                                Position::Text
                            },
                            hidden: HiddenAttributes::default(),
                        });
                    }
                }
                pos = end;
            } else if self.bytes[at] == b'<' {
                match self.skip_markup(at, &mut blocks) {
                    Some(next) => pos = next,
                    None => break,
                }
            } else {
                pos = at + 1;
            }
        }
        // Comments at the very end stay there, while text moves into `<body>`, so the template
        // code there becomes one comment, with the whitespace between its blocks
        let mut tail = self.bytes.len();
        let mut first = blocks.len();
        for (index, block) in blocks.iter().enumerate().rev() {
            if block.position != Position::PlainText
                || !self.bytes[block.range.end..tail]
                    .iter()
                    .all(|byte| is_whitespace(*byte))
            {
                break;
            }
            tail = block.range.start;
            first = index;
        }
        // Unless text comes before it, which moves into `<body>` too
        if let Some(last) = blocks
            .last()
            .filter(|_| first < blocks.len() && !self.text_before(blocks[first].range.start))
        {
            let range = blocks[first].range.start..last.range.end;
            blocks.truncate(first);
            blocks.push(Block {
                range,
                position: Position::Text,
                hidden: HiddenAttributes::default(),
            });
        }
        blocks
    }

    /// Whether text other than whitespace comes right before `start`.
    fn text_before(&self, start: usize) -> bool {
        self.bytes[..start]
            .iter()
            .rposition(|byte| !is_whitespace(*byte))
            .is_some_and(|at| self.bytes[at] != b'>')
    }

    /// Whether text other than whitespace and template code comes right after `end`.
    fn text_after(&mut self, end: usize) -> bool {
        let Some(offset) = self.bytes[end..]
            .iter()
            .position(|byte| !is_whitespace(*byte))
        else {
            return false;
        };
        let at = end + offset;
        if self.block_at(at).is_some() {
            return false;
        }
        // `<` starts markup only before these
        self.bytes[at] != b'<'
            || !self.bytes.get(at + 1).is_some_and(|next| {
                next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?')
            })
    }

    /// Position of the next byte that may start a block or markup.
    fn next_start(&self, from: usize) -> Option<usize> {
        let haystack = self.bytes.get(from..)?;
        let offset = match self.delimiters.starts[..] {
            [a] => memchr(a, haystack),
            [a, b] => memchr2(a, b, haystack),
            [a, b, c] => memchr3(a, b, c, haystack),
            ref starts => haystack.iter().position(|byte| starts.contains(byte)),
        }?;
        Some(from + offset)
    }

    /// End of the block starting at `at`, if one does.
    fn block_at(&mut self, at: usize) -> Option<usize> {
        let rest = &self.bytes[at..];
        if !self.delimiters.opens_with[usize::from(*rest.first()?)] {
            return None;
        }
        for index in 0..self.delimiters.pairs.len() {
            if rest.starts_with(&self.delimiters.pairs[index].open) {
                if let Some(end) = self.block_end(index, at) {
                    return Some(end);
                }
            }
        }
        None
    }

    /// End of the block of pair `index` opened at `at`, or `None` if it is never closed.
    fn block_end(&mut self, index: usize, at: usize) -> Option<usize> {
        let pair = &self.delimiters.pairs[index];
        let content_start = at + pair.open.len();
        let closer_at = self.find_closer(index, content_start)?;
        let pair = &self.delimiters.pairs[index];
        // Blocks do not nest, so a second opener means the first one was never closed
        if pair
            .open_finder
            .find(&self.bytes[content_start..closer_at])
            .is_some()
        {
            return None;
        }
        Some(closer_at + pair.close.len())
    }

    fn find_closer(&mut self, index: usize, from: usize) -> Option<usize> {
        match self.closers[index] {
            Closer::At(found) if found >= from => return Some(found),
            Closer::MissingFrom(start) if start <= from => return None,
            _ => {}
        }
        if let Some(offset) = self.delimiters.pairs[index]
            .close_finder
            .find(&self.bytes[from..])
        {
            self.closers[index] = Closer::At(from + offset);
            Some(from + offset)
        } else {
            self.closers[index] = Closer::MissingFrom(from);
            None
        }
    }

    /// Skip the markup starting with `<` at `at`, returning where text content resumes.
    /// Blocks inside a start tag go to `blocks`.
    /// `None` when the markup runs to the end of the input.
    fn skip_markup(&mut self, at: usize, blocks: &mut Vec<Block>) -> Option<usize> {
        let bytes = self.bytes;
        let rest = &bytes[at..];
        match rest.get(1)? {
            b'!' => {
                if rest.starts_with(b"<!--") {
                    // `<!-->` and `<!--->` are whole comments to the parser
                    for abrupt in [b"<!-->".as_slice(), b"<!--->"] {
                        if rest.starts_with(abrupt) {
                            return Some(at + abrupt.len());
                        }
                    }
                    let body = &rest[4..];
                    // `--!>` also ends a comment
                    let mut search = 0;
                    let end = loop {
                        let dashes = search + memmem::find(&body[search..], b"--")?;
                        match body.get(dashes + 2..) {
                            Some([b'>', ..]) => break dashes + 3,
                            Some([b'!', b'>', ..]) => break dashes + 4,
                            _ => search = dashes + 1,
                        }
                    };
                    Some(at + 4 + end)
                } else if rest.starts_with(b"<![CDATA[") && !self.foreign.is_empty() {
                    let content = at + 9;
                    let end = memmem::find(&rest[9..], b"]]>").map(|end| content + end);
                    self.find_text_blocks(content..end.unwrap_or(bytes.len()), blocks);
                    end.map(|end| end + 3)
                } else {
                    skip_past(bytes, at + 2, b'>')
                }
            }
            b'?' => skip_past(bytes, at + 2, b'>'),
            b'/' => match bytes.get(at + 2) {
                Some(byte) if byte.is_ascii_alphabetic() => {
                    let tag = self.skip_tag(at + 2, None)?;
                    let open_templates = self.open_templates;
                    self.leave_element(tag.name);
                    // Template code inside a closed `<template>` stays there
                    if open_templates == 1 && self.open_templates == 0 {
                        if let Some(first) = self.after_head.as_mut() {
                            *first = blocks.len();
                        }
                    }
                    // The parser ignores any later `</head>`
                    if !self.body_started
                        && self.open_templates == 0
                        && self.after_head.is_none()
                        && tag.name.eq_ignore_ascii_case(b"head")
                    {
                        self.after_head = Some(blocks.len());
                    }
                    Some(tag.end)
                }
                Some(b'>') => Some(at + 3),
                Some(_) => skip_past(bytes, at + 2, b'>'),
                None => None,
            },
            byte if byte.is_ascii_alphabetic() => {
                let Tag {
                    name,
                    end,
                    self_closing,
                } = self.skip_tag(at + 1, Some(blocks))?;
                self.leave_head(name, blocks);
                let foreign_element = self.enter_element(name, self_closing);
                if foreign_element
                    || !RAW_TEXT_ELEMENTS
                        .iter()
                        .any(|raw| raw.eq_ignore_ascii_case(name))
                {
                    return Some(end);
                }
                if name.eq_ignore_ascii_case(b"plaintext") {
                    return None;
                }
                let end_tag = self.find_end_tag(name, end);
                if name.eq_ignore_ascii_case(b"title") || name.eq_ignore_ascii_case(b"textarea") {
                    self.find_text_blocks(end..end_tag.unwrap_or(bytes.len()), blocks);
                }
                end_tag
            }
            _ => Some(at + 1),
        }
    }

    fn in_foreign(&self) -> bool {
        self.foreign.last().is_some_and(|element| element.foreign)
    }

    /// Track the start tag `name` for the rules that apply to its content, returning whether it
    /// is an `<svg>` or `<math>` element itself, which is never raw text.
    fn enter_element(&mut self, name: &'h [u8], self_closing: bool) -> bool {
        let matches = |names: &[&[u8]]| names.iter().any(|known| known.eq_ignore_ascii_case(name));
        if self.in_foreign() && matches(&HTML_BREAKOUT_ELEMENTS) {
            self.leave_foreign();
        }
        let foreign_element = self.in_foreign();
        // Content of `<template>` stays inside it
        if self.open_templates == 0 && !matches(&HEAD_ELEMENTS) {
            self.body_started = true;
        } else if !foreign_element && name.eq_ignore_ascii_case(b"template") {
            self.open_templates += 1;
        }
        if !foreign_element {
            let table = Table {
                foreign_depth: self.foreign.len(),
                ..Table::default()
            };
            match self.tables.last_mut() {
                // Content of `<template>` inside a table does not change the table
                Some(open) if open.templates > 0 => {
                    if name.eq_ignore_ascii_case(b"template") {
                        open.templates += 1;
                    }
                }
                // Outside a cell, the parser closes the open table first
                Some(open) if name.eq_ignore_ascii_case(b"table") && open.cell.is_none() => {
                    *open = table;
                }
                Some(open) if !name.eq_ignore_ascii_case(b"table") => open.enter(name),
                _ if name.eq_ignore_ascii_case(b"table") => self.tables.push(table),
                _ => {}
            }
        }
        // Deeper nesting is left untracked, which keeps end tags cheap
        if self_closing || self.foreign.len() >= MAX_TRACKED_NESTING {
            return foreign_element;
        }
        if matches(&[b"svg", b"math"]) {
            // Inside `<svg>` or `<math>`, these are elements of the outer one
            let svg = match self.foreign.last().filter(|top| top.foreign) {
                Some(top) => top.svg,
                None => name.eq_ignore_ascii_case(b"svg"),
            };
            self.foreign.push(NamespaceSwitch {
                name,
                foreign: true,
                svg,
            });
        } else if let Some(&NamespaceSwitch { svg, .. }) =
            self.foreign.last().filter(|top| top.foreign)
        {
            let integration_points: &[&[u8]] = if svg {
                &SVG_INTEGRATION_POINTS
            } else {
                &MATHML_INTEGRATION_POINTS
            };
            if matches(integration_points) {
                self.foreign.push(NamespaceSwitch {
                    name,
                    foreign: false,
                    svg,
                });
            }
        }
        foreign_element
    }

    /// After `</head>`, the parser moves head elements back into `<head>` but leaves comments in
    /// place, so template code before such an element becomes text, which starts the body.
    fn leave_head(&mut self, name: &[u8], blocks: &mut [Block]) {
        let Some(first) = self.after_head else {
            return;
        };
        if self.body_started {
            self.after_head = None;
        } else if self.open_templates == 0
            && !name.eq_ignore_ascii_case(b"html")
            && !name.eq_ignore_ascii_case(b"head")
            && HEAD_ELEMENTS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
        {
            let mut converted = false;
            for block in &mut blocks[first..] {
                if block.position == Position::Text {
                    block.position = Position::PlainText;
                    converted = true;
                }
            }
            if converted {
                self.body_started = true;
                self.after_head = None;
            } else {
                // Blocks before this element are not text positions, so skip them next time
                self.after_head = Some(blocks.len());
            }
        }
    }

    /// Track the end tag `name`. `</p>` and `</br>` close `<svg>` and `<math>` too.
    fn leave_element(&mut self, name: &[u8]) {
        let matches = |names: &[&[u8]]| names.iter().any(|known| known.eq_ignore_ascii_case(name));
        if self.tables.is_empty() && self.open_templates == 0 && matches(&[b"body", b"html"]) {
            self.after_body = true;
        }
        if !self.in_foreign() && name.eq_ignore_ascii_case(b"template") {
            self.open_templates = self.open_templates.saturating_sub(1);
        }
        let in_foreign = self.in_foreign();
        match self.tables.last_mut() {
            Some(open) if open.templates > 0 => {
                if name.eq_ignore_ascii_case(b"template") {
                    open.templates -= 1;
                }
            }
            // Closes `<svg>` and `<math>` opened inside the table too
            Some(open) if name.eq_ignore_ascii_case(b"table") => {
                let depth = open.foreign_depth;
                self.tables.pop();
                self.foreign.truncate(depth);
            }
            Some(open) if !in_foreign => open.leave(name),
            _ => {}
        }
        if let Some(open) = self
            .foreign
            .iter()
            .rposition(|element| element.name.eq_ignore_ascii_case(name))
        {
            self.foreign.truncate(open);
        } else if self.in_foreign()
            && (name.eq_ignore_ascii_case(b"p") || name.eq_ignore_ascii_case(b"br"))
        {
            self.leave_foreign();
        }
    }

    fn leave_foreign(&mut self) {
        while self.in_foreign() {
            self.foreign.pop();
        }
    }

    /// Blocks in the text of `<title>` or `<textarea>`, which the parser escapes.
    fn find_text_blocks(&mut self, text: Range<usize>, blocks: &mut Vec<Block>) {
        let mut pos = text.start;
        while let Some(at) = self.next_start(pos).filter(|at| *at < text.end) {
            match self.block_at(at) {
                Some(end) if end <= text.end => {
                    blocks.push(Block {
                        range: at..end,
                        position: Position::PlainText,
                        hidden: HiddenAttributes::default(),
                    });
                    pos = end;
                }
                _ => pos = at + 1,
            }
        }
    }

    /// Skip a tag from its name at `start` to its closing `>`. Quoted attribute values may
    /// contain `>`.
    /// With `blocks`, template code between attributes and in unquoted values goes there.
    fn skip_tag(&mut self, start: usize, mut blocks: Option<&mut Vec<Block>>) -> Option<Tag<'h>> {
        let bytes = self.bytes;
        let find_blocks = blocks.is_some();
        let mut self_closing = false;
        self.generated_names.clear();
        let mut pos = start;
        // Template code right after the name, as in `<li{% if a %}`, starts the attributes
        while pos < bytes.len()
            && !is_name_end(bytes[pos])
            && self.block_at_if(find_blocks, pos).is_none()
        {
            pos += 1;
        }
        let name = &bytes[start..pos];
        let mut in_tag: Vec<Block> = Vec::new();
        let mut previous: Option<Attribute> = None;
        loop {
            let separator = pos;
            while pos < bytes.len() && (is_whitespace(bytes[pos]) || bytes[pos] == b'/') {
                pos += 1;
            }
            if *bytes.get(pos)? == b'>' {
                self_closing = pos > separator && bytes[pos - 1] == b'/';
                pos += 1;
                break;
            }
            let attribute_start = pos;
            let mut kept = false;
            // An attribute name may start with `=`
            let mut first = true;
            // Text of the name after its last template block, as in `{% if a %}style`
            let mut name_part = pos;
            while pos < bytes.len() && !is_name_end(bytes[pos]) && (first || bytes[pos] != b'=') {
                first = false;
                match self.block_at_if(find_blocks, pos) {
                    Some(end) => {
                        self.note_generated_name(name_part..pos);
                        kept = true;
                        pos = end;
                        name_part = pos;
                    }
                    None => pos += 1,
                }
            }
            let name_end = pos;
            while pos < bytes.len() && is_whitespace(bytes[pos]) {
                pos += 1;
            }
            let mut value = None;
            if bytes.get(pos) == Some(&b'=') {
                let rewritten = is_rewritten(&bytes[attribute_start..name_end]);
                (pos, value) = self.skip_attribute_value(pos + 1, find_blocks, rewritten)?;
            } else {
                pos = name_end;
            }
            if find_blocks {
                let mut range = attribute_start..pos;
                // Without whitespace in between, the serializer would separate the two
                if let Some(previous) = previous.as_ref().filter(|_| attribute_start == separator) {
                    if kept || previous.kept {
                        range.start = previous.range.start;
                        if previous.kept {
                            in_tag.pop();
                        }
                        kept = true;
                    }
                }
                if kept {
                    in_tag.push(Block {
                        range: range.clone(),
                        position: Position::Attribute,
                        hidden: HiddenAttributes::default(),
                    });
                } else if let Some(value) = value {
                    in_tag.push(Block {
                        range: value,
                        position: Position::Value,
                        hidden: HiddenAttributes::default(),
                    });
                }
                previous = Some(Attribute { range, kept });
                self.note_generated_name(name_part..name_end);
            }
            // A value that is missing before `>`
            if bytes.get(pos) == Some(&b'>') {
                pos += 1;
                break;
            }
        }
        if let Some(blocks) = blocks.as_mut() {
            merge_tag_blocks(in_tag, &self.generated_names, bytes, blocks);
        }
        Some(Tag {
            name,
            end: pos,
            self_closing,
        })
    }

    /// Skip an attribute value from after its `=`, returning the position after it and, for an
    /// unquoted value that holds template code, its range.
    fn skip_attribute_value(
        &mut self,
        mut pos: usize,
        find_blocks: bool,
        rewritten: bool,
    ) -> Option<(usize, Option<Range<usize>>)> {
        let bytes = self.bytes;
        while pos < bytes.len() && is_whitespace(bytes[pos]) {
            pos += 1;
        }
        match bytes.get(pos)? {
            &quote @ (b'"' | b'\'') => {
                let start = pos;
                let mut close = skip_past(bytes, pos + 1, quote)? - 1;
                if !find_blocks {
                    return Some((close + 1, None));
                }
                let mut kept = false;
                pos += 1;
                let opens_with = &self.delimiters.opens_with;
                while let Some(offset) = bytes[pos..close]
                    .iter()
                    .position(|byte| opens_with[usize::from(*byte)])
                {
                    let at = pos + offset;
                    match self.block_at(at) {
                        Some(end) => {
                            // The value ends at the first quote after template code holding one
                            if end > close {
                                close = skip_past(bytes, end, quote)? - 1;
                            }
                            // The serializer writes values in double quotes and escapes these,
                            // the parser turns `\r\n` into `\n`, and rewritten values change
                            let code = &bytes[at..end];
                            kept |= rewritten
                                || code.contains(&quote)
                                || memchr3(b'&', b'"', b'\r', code).is_some()
                                || memchr2(b'<', b'>', code).is_some()
                                || memmem::find(code, "\u{A0}".as_bytes()).is_some();
                            pos = end;
                        }
                        None => pos = at + 1,
                    }
                }
                Some((close + 1, kept.then_some(start..close + 1)))
            }
            b'>' => Some((pos, None)),
            _ => {
                let start = pos;
                let mut has_block = false;
                while pos < bytes.len() && !is_whitespace(bytes[pos]) && bytes[pos] != b'>' {
                    match self.block_at_if(find_blocks, pos) {
                        Some(end) => {
                            has_block = true;
                            pos = end;
                        }
                        None => pos += 1,
                    }
                }
                Some((pos, has_block.then_some(start..pos)))
            }
        }
    }

    fn note_generated_name(&mut self, name: Range<usize>) {
        if HiddenAttributes::is_generated(&self.bytes[name.clone()]) {
            self.generated_names.push(name);
        }
    }

    /// End of the template block at `at`, if blocks are searched for.
    #[inline]
    fn block_at_if(&mut self, find_blocks: bool, at: usize) -> Option<usize> {
        if find_blocks && self.delimiters.opens_with[usize::from(self.bytes[at])] {
            self.block_at(at)
        } else {
            None
        }
    }

    /// Position of the `</name` end tag of a raw text element, searching from `from`.
    fn find_end_tag(&self, name: &[u8], from: usize) -> Option<usize> {
        let bytes = self.bytes;
        let mut pos = from;
        loop {
            let at = pos + memmem::find(&bytes[pos..], b"</")?;
            let name_end = at + 2 + name.len();
            if bytes
                .get(at + 2..name_end)
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name))
                && bytes.get(name_end).is_none_or(|&byte| is_name_end(byte))
            {
                return Some(at);
            }
            pos = at + 2;
        }
    }
}

/// Join the blocks between attributes of one tag, with everything between them, into one.
/// Attributes inside conditional code stay as written, so the parser drops none of them as
/// duplicates, as with `{% if a %}class="x"{% else %}class="y"{% endif %}`.
fn merge_tag_blocks(
    in_tag: Vec<Block>,
    generated_names: &[Range<usize>],
    bytes: &[u8],
    blocks: &mut Vec<Block>,
) {
    let mut attributes = in_tag
        .iter()
        .filter(|block| block.position == Position::Attribute);
    let span = match (attributes.next(), attributes.next_back()) {
        (Some(first), Some(last)) => Some(first.range.start..last.range.end),
        (Some(only), None) => Some(only.range.clone()),
        _ => None,
    };
    let Some(span) = span else {
        blocks.extend(in_tag);
        return;
    };
    let mut hidden = HiddenAttributes::default();
    for name in generated_names {
        if span.start <= name.start && name.end <= span.end {
            hidden.add(&bytes[name.clone()]);
        }
    }
    let mut merged = false;
    for block in in_tag {
        if block.range.end <= span.start || block.range.start >= span.end {
            blocks.push(block);
        } else if !merged {
            merged = true;
            blocks.push(Block {
                range: span.clone(),
                position: Position::Attribute,
                hidden,
            });
        }
    }
}

/// Position after the first `needle` at or after `from`.
fn skip_past(bytes: &[u8], from: usize, needle: u8) -> Option<usize> {
    memchr(needle, &bytes[from..]).map(|offset| from + offset + 1)
}

/// Whether the serializer rewrites values of this attribute: CSS in `style`, and URLs.
fn is_rewritten(name: &[u8]) -> bool {
    [
        b"style".as_slice(),
        b"href",
        b"src",
        b"srcset",
        b"poster",
        b"background",
        b"xlink:href",
    ]
    .iter()
    .any(|rewritten| name.eq_ignore_ascii_case(rewritten))
}

fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0C')
}

fn is_name_end(byte: u8) -> bool {
    is_whitespace(byte) || byte == b'/' || byte == b'>'
}
