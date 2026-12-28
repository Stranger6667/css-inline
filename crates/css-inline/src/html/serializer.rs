use super::{
    attributes::Attributes,
    document::Document,
    node::{ElementData, NodeData, NodeId},
    templates::{HiddenAttributes, Templates},
    variables::{
        contains_var, skip_comment, CssVariables, CustomProperties, DropDefinitions, NoVariables,
        VariableScope,
    },
    DocumentStyleMap, InliningMode,
};
use crate::{html::ElementStyles, parser, InlineError, Url};
use html5ever::{local_name, ns, tendril::StrTendril, LocalName, QualName};
use memchr::{memchr, memchr2, memchr3, memchr3_iter, memmem};
use smallvec::{smallvec, SmallVec};
use std::{borrow::Cow, io::Write};

/// Which HTML attributes are added to repeat CSS for email clients that ignore it.
#[derive(Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct AttributeConversions {
    pub(crate) width: bool,
    pub(crate) height: bool,
    /// `bgcolor`, `align`, `valign`, `cellspacing` and `border`.
    pub(crate) other: bool,
}

impl AttributeConversions {
    fn any(self) -> bool {
        self.width || self.height || self.other
    }
}

/// Check if an element supports width/height HTML attributes.
#[inline]
fn supports_dimension_attrs(name: &LocalName) -> bool {
    matches!(
        *name,
        local_name!("table") | local_name!("td") | local_name!("th") | local_name!("img")
    )
}

/// Check if an element is a table element (supports percentage values).
#[inline]
fn is_table_element(name: &LocalName) -> bool {
    matches!(
        *name,
        local_name!("table") | local_name!("td") | local_name!("th")
    )
}

/// Extracted dimension value for HTML attribute.
#[derive(Clone, Copy)]
enum DimensionValue<'a> {
    /// Numeric value without suffix (for px/unitless)
    Numeric(&'a str),
    /// Numeric value that needs % suffix when written
    Percent(&'a str),
    /// The "auto" keyword
    Auto,
}

impl DimensionValue<'_> {
    #[inline]
    fn write_to<W: Write>(&self, writer: &mut W) -> Result<(), InlineError> {
        match self {
            DimensionValue::Numeric(n) => writer.write_all(n.as_bytes())?,
            DimensionValue::Percent(n) => {
                writer.write_all(n.as_bytes())?;
                writer.write_all(b"%")?;
            }
            DimensionValue::Auto => writer.write_all(b"auto")?,
        }
        Ok(())
    }
}

/// Extract dimension value for HTML attribute from CSS value.
#[inline]
#[allow(clippy::arithmetic_side_effects)]
fn extract_dimension_value(value: &str, allow_percent: bool) -> Option<DimensionValue<'_>> {
    let value = value.trim();
    let value = parser::strip_important(value).unwrap_or(value);

    if value.eq_ignore_ascii_case("auto") {
        return Some(DimensionValue::Auto);
    }

    // Find where the numeric part ends
    let bytes = value.as_bytes();
    let mut end = 0;
    let mut has_dot = false;

    // Handle optional leading sign
    if bytes.first() == Some(&b'-') || bytes.first() == Some(&b'+') {
        end = 1;
    }

    // Parse digits and optional decimal point
    while end < bytes.len() {
        match bytes[end] {
            b'0'..=b'9' => end += 1,
            b'.' if !has_dot => {
                has_dot = true;
                end += 1;
            }
            _ => break,
        }
    }

    // Must have at least one digit
    if end == 0 || (end == 1 && (bytes[0] == b'-' || bytes[0] == b'+')) {
        return None;
    }

    let numeric_part = &value[..end];
    // Trim whitespace between number and unit (e.g., "100 px") for lenient parsing
    let unit_part = value[end..].trim();

    if unit_part.is_empty() || unit_part.eq_ignore_ascii_case("px") {
        Some(DimensionValue::Numeric(numeric_part))
    } else if unit_part == "%" && allow_percent {
        // Percentage - only allowed for table elements
        Some(DimensionValue::Percent(numeric_part))
    } else {
        None
    }
}

/// Find a style property value from stylesheet rules (not pre-existing inline styles).
#[inline]
fn find_style_value<'a>(styles: ElementStyles<'a>, property: &str) -> Option<&'a str> {
    styles
        .iter()
        .rev()
        .find(|(name, _)| name.eq_ignore_ascii_case(property))
        .map(|(_, value)| value)
}

/// Find a property value in an element's inline `style` attribute (last declaration wins).
fn find_inline_style_value<'a>(style: &'a str, property: &str) -> Option<&'a str> {
    let mut css_parser = cssparser::Parser::new(style);
    let mut declaration_parser = parser::CSSDeclarationListParser;
    let declarations = cssparser::RuleBodyParser::new(&mut css_parser, &mut declaration_parser);
    let mut found = None;
    for (name, value) in declarations.flatten() {
        if name.eq_ignore_ascii_case(property) {
            found = Some(value);
        }
    }
    found
}

/// Pick the cascade-effective value between an inline `style` declaration and a stylesheet rule.
/// Precedence (high to low): inline `!important`, stylesheet `!important`, inline, stylesheet.
fn effective_value<'a>(inline: Option<&'a str>, stylesheet: Option<&'a str>) -> Option<&'a str> {
    let important = |v: &str| parser::strip_important(v).is_some();
    if inline.is_some_and(important) {
        inline
    } else if stylesheet.is_some_and(important) {
        stylesheet
    } else {
        inline.or(stylesheet)
    }
}

/// The cascade-effective value of `longhand`, unless `shorthand` resets it.
fn effective_longhand_value<'a>(
    style_attr: Option<&'a str>,
    styles: Option<ElementStyles<'a>>,
    longhand: &str,
    shorthand: &str,
) -> Option<&'a str> {
    let mut winner: Option<(bool, bool, &'a str)> = None;
    let mut declare = |name: &str, value: &'a str| {
        let is_longhand = name.eq_ignore_ascii_case(longhand);
        if is_longhand || name.eq_ignore_ascii_case(shorthand) {
            let important = parser::strip_important(value).is_some();
            if winner.is_none_or(|(winner_important, ..)| important >= winner_important) {
                winner = Some((important, is_longhand, value));
            }
        }
    };
    for (name, value) in styles.into_iter().flat_map(ElementStyles::iter) {
        declare(name, value);
    }
    if let Some(style) = style_attr {
        let mut css_parser = cssparser::Parser::new(style);
        let mut declaration_parser = parser::CSSDeclarationListParser;
        for (name, value) in
            cssparser::RuleBodyParser::new(&mut css_parser, &mut declaration_parser).flatten()
        {
            declare(&name, value);
        }
    }
    winner.and_then(|(_, is_longhand, value)| is_longhand.then_some(value))
}

/// A CSS value without `!important` and surrounding whitespace.
fn plain_value(value: &str) -> &str {
    let value = value.trim();
    parser::strip_important(value).unwrap_or(value).trim()
}

/// The `bgcolor` for a `background-color`: a hex color, with `#abc` written as `#aabbcc` as some
/// clients misread the short form, or a color name.
fn color_attribute(value: &str) -> Option<String> {
    let value = plain_value(value);
    if let Some(hex) = value.strip_prefix('#') {
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            3 => {
                let mut color = String::with_capacity(7);
                color.push('#');
                for digit in hex.chars() {
                    color.push(digit);
                    color.push(digit);
                }
                Some(color)
            }
            6 => Some(value.to_string()),
            _ => None,
        };
    }
    let is_keyword = [
        "transparent",
        "currentcolor",
        "inherit",
        "initial",
        "unset",
        "revert",
    ]
    .iter()
    .any(|keyword| value.eq_ignore_ascii_case(keyword));
    (!value.is_empty() && !is_keyword && value.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .then(|| value.to_ascii_lowercase())
}

/// The keyword from `allowed` that `value` is.
fn keyword<'k>(value: &str, allowed: &[&'k str]) -> Option<&'k str> {
    let value = plain_value(value);
    allowed
        .iter()
        .copied()
        .find(|keyword| value.eq_ignore_ascii_case(keyword))
}

/// Whether a `margin` shorthand sets both horizontal margins to `auto`.
fn centers_horizontally(margin: &str) -> bool {
    let values: SmallVec<[&str; 4]> = plain_value(margin).split_ascii_whitespace().collect();
    let (right, left) = match values.as_slice() {
        [all] => (*all, *all),
        [_, horizontal] | [_, horizontal, _] => (*horizontal, *horizontal),
        [_, right, _, left] => (*right, *left),
        _ => return false,
    };
    right.eq_ignore_ascii_case("auto") && left.eq_ignore_ascii_case("auto")
}

#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
pub(crate) fn serialize_to<'a, W: Write>(
    document: &Document<'_>,
    writer: &mut W,
    styles: DocumentStyleMap<'a>,
    keep_style_tags: bool,
    keep_link_tags: bool,
    minify_css: bool,
    head_style: Option<&str>,
    mode: InliningMode,
    attributes: AttributeConversions,
    keep_classes: bool,
    keep_ids: bool,
    keep_important: bool,
    rewrite_urls_against: Option<&'a Url>,
    variables: CssVariables,
) -> Result<(), InlineError> {
    let sink = Sink::new(
        document,
        NodeId::document_id(),
        keep_style_tags,
        keep_link_tags,
        minify_css,
        head_style,
        mode,
        attributes,
        keep_classes,
        keep_ids,
    );
    match variables {
        CssVariables::Keep => {
            let mut ser = HtmlSerializer::new(
                writer,
                styles,
                NoVariables,
                rewrite_urls_against,
                keep_important,
                document.escape_markup,
            );
            sink.serialize(&mut ser)?;
        }
        CssVariables::Drop => {
            let mut ser = HtmlSerializer::new(
                writer,
                styles,
                DropDefinitions,
                rewrite_urls_against,
                keep_important,
                document.escape_markup,
            );
            sink.serialize(&mut ser)?;
        }
        CssVariables::Resolve(registered) => {
            let mut variables = CustomProperties::default();
            variables.register(&registered);
            let mut ser = HtmlSerializer::new(
                writer,
                styles,
                variables,
                rewrite_urls_against,
                keep_important,
                document.escape_markup,
            );
            sink.serialize(&mut ser)?;
        }
    }
    Ok(())
}

/// Intermediary structure for serializing an HTML document.
#[allow(clippy::struct_excessive_bools)]
struct Sink<'a> {
    document: &'a Document<'a>,
    node: NodeId,
    keep_style_tags: bool,
    keep_link_tags: bool,
    minify_css: bool,
    /// A new `<style>` written as the last child of `<head>`.
    head_style: Option<&'a str>,
    inlining_mode: InliningMode,
    attributes: AttributeConversions,
    keep_classes: bool,
    keep_ids: bool,
}

impl<'a> Sink<'a> {
    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    fn new(
        document: &'a Document<'a>,
        node: NodeId,
        keep_style_tags: bool,
        keep_link_tags: bool,
        minify_css: bool,
        head_style: Option<&'a str>,
        inlining_mode: InliningMode,
        attributes: AttributeConversions,
        keep_classes: bool,
        keep_ids: bool,
    ) -> Sink<'a> {
        Sink {
            document,
            node,
            keep_style_tags,
            keep_link_tags,
            minify_css,
            head_style,
            inlining_mode,
            attributes,
            keep_classes,
            keep_ids,
        }
    }
    #[inline]
    fn should_skip_element(&self, node: NodeId, element: &ElementData) -> bool {
        if element.name.local == local_name!("style") {
            !self.keep_style_tags
                && element.attributes.get_css_inline() != Some("keep")
                && !self.document.is_kept_stylesheet(node)
        } else if element.name.local == local_name!("link")
            && element
                .attributes
                .get(local_name!("rel"))
                .is_some_and(|rel| rel.eq_ignore_ascii_case("stylesheet"))
        {
            !self.keep_link_tags && !self.document.is_kept_stylesheet(node)
        } else {
            element.name.local == local_name!("html")
                && matches!(self.inlining_mode, InliningMode::Fragment)
        }
    }

    /// Walk the tree with an explicit stack: deeply nested HTML would overflow the call stack.
    fn serialize<W: Write, V: VariableScope>(
        &self,
        serializer: &mut HtmlSerializer<'_, W, V>,
    ) -> Result<(), InlineError> {
        let mut open = Vec::new();
        let mut next = Some(self.node);
        loop {
            let node = if let Some(node) = next {
                if self.open(node, serializer)? {
                    open.push(node);
                    next = self.document[node].first_child;
                    continue;
                }
                node
            } else {
                let Some(node) = open.pop() else {
                    return Ok(());
                };
                if let NodeData::Element { element, .. } = &self.document[node].data {
                    if element.name.local == local_name!("head") {
                        if let Some(css) = self.head_style {
                            serializer.write_at_rules_style(css)?;
                        }
                    }
                    serializer.end_elem(&element.name)?;
                }
                node
            };
            next = if open.is_empty() {
                None
            } else {
                self.document[node].next_sibling
            };
        }
    }

    /// Write the start of `node`, or all of it if it has no children to write.
    /// Returns whether its children and end tag come next.
    fn open<W: Write, V: VariableScope>(
        &self,
        node: NodeId,
        serializer: &mut HtmlSerializer<'_, W, V>,
    ) -> Result<bool, InlineError> {
        match &self.document[node].data {
            NodeData::Element {
                element,
                inlining_ignored,
            } => {
                if self.should_skip_element(node, element) {
                    return Ok(false);
                }

                let style_node_id = if *inlining_ignored { None } else { Some(node) };

                serializer.start_elem(
                    &element.name,
                    &element.attributes,
                    style_node_id,
                    self.minify_css,
                    self.attributes,
                    self.keep_classes,
                    self.keep_ids,
                    self.document.templates.as_ref(),
                )?;

                // The parser drops one newline right after these start tags, so a leading newline
                // in the content needs another one in front to survive a re-parse.
                if element.name.ns == ns!(html)
                    && matches!(
                        element.name.local,
                        local_name!("pre") | local_name!("textarea") | local_name!("listing")
                    )
                {
                    if let Some(NodeData::Text { text }) = self.document[node]
                        .first_child
                        .map(|child| &self.document[child].data)
                    {
                        if text.as_str(self.document.text_input()).starts_with('\n') {
                            serializer.write_newline()?;
                        }
                    }
                }
                Ok(true)
            }
            NodeData::Document => Ok(true),
            NodeData::Doctype { content } => serializer.write_doctype(content).map(|()| false),
            NodeData::Text { text } => serializer
                .write_text(
                    text.as_str(self.document.text_input()),
                    self.document.templates.as_ref(),
                )
                .map(|()| false),
            NodeData::Comment { text } => serializer
                .write_comment(text, self.document.templates.as_ref())
                .map(|()| false),
            NodeData::Template { text } => serializer.write_raw(text).map(|()| false),
        }
    }
}

struct ElemInfo {
    html_name: Option<LocalName>,
    ignore_children: bool,
    /// `data-css-inline="ignore"`: its URLs stay as written.
    inlining_ignored: bool,
}

/// Inspired by HTML serializer from `html5ever`
/// Source: <https://github.com/servo/html5ever/blob/98d3c0cd01471af997cd60849a38da45a9414dfd/html5ever/src/serialize/mod.rs#L77>
struct HtmlSerializer<'a, Wr: Write, V: VariableScope> {
    writer: Wr,
    styles: DocumentStyleMap<'a>,
    stack: Vec<ElemInfo>,
    style_buffer: SmallVec<[Vec<u8>; 8]>,
    variables: V,
    rewrite_urls_against: Option<&'a Url>,
    css_buffer: Vec<u8>,
    keep_important: bool,
    /// Escape `<` and `>` in attribute values, and `&` too in `style` values.
    escape_markup: bool,
}

impl<'a, W: Write, V: VariableScope> HtmlSerializer<'a, W, V> {
    fn new(
        writer: W,
        styles: DocumentStyleMap<'a>,
        variables: V,
        rewrite_urls_against: Option<&'a Url>,
        keep_important: bool,
        escape_markup: bool,
    ) -> Self {
        let mut stack = Vec::with_capacity(8);
        stack.push(ElemInfo {
            html_name: None,
            ignore_children: false,
            inlining_ignored: false,
        });
        HtmlSerializer {
            writer,
            styles,
            stack,
            style_buffer: smallvec![],
            variables,
            rewrite_urls_against,
            css_buffer: Vec::new(),
            keep_important,
            escape_markup,
        }
    }

    fn parent(&mut self) -> &mut ElemInfo {
        self.stack.last_mut().expect("no parent ElemInfo")
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn write_escaped(&mut self, text: &str) -> Result<(), InlineError> {
        let bytes = text.as_bytes();
        let mut last_end = 0;
        // U+00A0 is the only escaped non-ASCII character, and `0xC2` starts its UTF-8 form.
        // Without that byte, a SIMD scan for the three ASCII characters is enough.
        if memchr(0xC2, bytes).is_none() {
            for idx in memchr3_iter(b'&', b'<', b'>', bytes) {
                let escaped: &[u8] = match bytes[idx] {
                    b'&' => b"&amp;",
                    b'<' => b"&lt;",
                    _ => b"&gt;",
                };
                self.writer.write_all(&bytes[last_end..idx])?;
                self.writer.write_all(escaped)?;
                last_end = idx + 1;
            }
        } else {
            let mut idx = 0;
            while idx < bytes.len() {
                let (escaped, width): (&[u8], usize) = match bytes[idx] {
                    b'&' => (b"&amp;", 1),
                    b'<' => (b"&lt;", 1),
                    b'>' => (b"&gt;", 1),
                    0xC2 if bytes.get(idx + 1) == Some(&0xA0) => (b"&nbsp;", 2),
                    _ => {
                        idx += 1;
                        continue;
                    }
                };
                self.writer.write_all(&bytes[last_end..idx])?;
                self.writer.write_all(escaped)?;
                idx += width;
                last_end = idx;
            }
        }
        self.writer.write_all(&bytes[last_end..])?;
        Ok(())
    }

    /// Write a space and the attribute name with its namespace prefix.
    fn write_attribute_name(
        &mut self,
        name: &QualName,
        templates: Option<&Templates>,
    ) -> Result<(), InlineError> {
        self.writer.write_all(b" ")?;
        match name.ns {
            ns!() => (),
            ns!(xml) => self.writer.write_all(b"xml:")?,
            ns!(xmlns) => {
                if name.local != local_name!("xmlns") {
                    self.writer.write_all(b"xmlns:")?;
                }
            }
            ns!(xlink) => self.writer.write_all(b"xlink:")?,
            _ => {
                self.writer.write_all(b"unknown_namespace:")?;
            }
        }
        let mut rest = &*name.local;
        if let Some(templates) = templates {
            while let Some((before, block, after)) = templates.split_text(rest) {
                self.writer.write_all(before.as_bytes())?;
                self.writer.write_all(block.as_bytes())?;
                rest = after;
            }
        }
        self.writer.write_all(rest.as_bytes())?;
        Ok(())
    }

    /// Write a `style` attribute with the inlined declarations, followed by template code from the
    /// original value, so the declarations it renders win. Those in `important` win over it.
    fn write_merged_style(
        &mut self,
        inlined: &[u8],
        important: &[u8],
        template_style: Option<&str>,
        rewrite_urls_against: Option<&Url>,
        minify_css: bool,
    ) -> Result<(), InlineError> {
        // A quoted value keeps its quotes, as the template code inside may hold the other kind
        let (quote, code) = match template_style {
            Some(code) => {
                let (quote, code) = unquote(code);
                (quote, Some(code))
            }
            None => (b'"', None),
        };
        self.writer.write_all(b" style=")?;
        self.writer.write_all(&[quote])?;
        self.write_inlined_css(inlined, quote, rewrite_urls_against)?;
        if let Some(code) = code {
            if minify_css && !inlined.is_empty() {
                self.writer.write_all(b";")?;
            }
            self.writer.write_all(code.as_bytes())?;
            if !important.is_empty() && !ends_with_terminator(code) {
                self.writer.write_all(b";")?;
            }
        }
        self.write_inlined_css(important, quote, rewrite_urls_against)?;
        self.writer.write_all(&[quote])?;
        Ok(())
    }

    /// Write inlined declarations into a `style` attribute delimited by `quote`.
    fn write_inlined_css(
        &mut self,
        inlined: &[u8],
        quote: u8,
        rewrite_urls_against: Option<&Url>,
    ) -> Result<(), InlineError> {
        if quote == b'\'' {
            let mut css = Vec::with_capacity(inlined.len());
            match rewrite_urls_against {
                Some(base) => write_css_with_absolute_urls(&mut css, inlined, base, true)?,
                None => css.extend_from_slice(inlined),
            }
            for (index, part) in css.split(|byte| *byte == b'\'').enumerate() {
                if index > 0 {
                    self.writer.write_all(b"&#39;")?;
                }
                self.writer.write_all(part)?;
            }
        } else if let Some(base) = rewrite_urls_against {
            write_css_with_absolute_urls(&mut self.writer, inlined, base, true)?;
        } else {
            self.writer.write_all(inlined)?;
        }
        Ok(())
    }

    /// Write an attribute value, with template code from placeholders the parser put there.
    fn write_attribute_value_with_templates(
        &mut self,
        value: &str,
        templates: Option<&Templates>,
    ) -> Result<(), InlineError> {
        let mut rest = value;
        if let Some(templates) = templates {
            while let Some((before, block, after)) = templates.split_text(rest) {
                self.write_attributes(before)?;
                self.writer.write_all(block.as_bytes())?;
                rest = after;
            }
        }
        self.write_attributes(rest)
    }

    /// Write the HTML attributes other than `width` and `height` that repeat the CSS of an
    /// element, unless the element already has them.
    fn write_converted_attributes(
        &mut self,
        name: &LocalName,
        attrs: &Attributes,
        hidden: HiddenAttributes,
        style_attr: Option<&str>,
        styles: Option<ElementStyles<'_>>,
    ) -> Result<(), InlineError> {
        let value = |property: &str| {
            effective_value(
                style_attr.and_then(|style| find_inline_style_value(style, property)),
                styles.and_then(|styles| find_style_value(styles, property)),
            )
        };
        let longhand = |longhand: &str, shorthand: &str| {
            effective_longhand_value(style_attr, styles, longhand, shorthand)
        };
        let is_cell = matches!(
            *name,
            local_name!("tr") | local_name!("td") | local_name!("th")
        );
        let is_table = *name == local_name!("table");
        let is_image = *name == local_name!("img");
        if (is_table || is_cell) && !hidden.bgcolor && !attrs.contains(local_name!("bgcolor")) {
            if let Some(color) =
                longhand("background-color", "background").and_then(color_attribute)
            {
                self.write_attribute(b"bgcolor", color.as_bytes())?;
            }
        }
        if !hidden.align && !attrs.contains(local_name!("align")) {
            let align = if is_table || is_image {
                value("float")
                    .and_then(|float| keyword(float, &["left", "right"]))
                    .or_else(|| {
                        (value("margin").is_some_and(centers_horizontally)
                            && ["margin-left", "margin-right"].iter().all(|side| {
                                longhand(side, "margin").is_none_or(|margin| {
                                    plain_value(margin).eq_ignore_ascii_case("auto")
                                })
                            }))
                        .then_some("center")
                    })
            } else if is_cell || matches!(*name, local_name!("p") | local_name!("div")) {
                value("text-align")
                    .and_then(|align| keyword(align, &["left", "right", "center", "justify"]))
            } else {
                None
            };
            if let Some(align) = align {
                self.write_attribute(b"align", align.as_bytes())?;
            }
        }
        if is_cell && !hidden.valign && !attrs.contains(local_name!("valign")) {
            if let Some(valign) = value("vertical-align")
                .and_then(|align| keyword(align, &["top", "middle", "bottom", "baseline"]))
            {
                self.write_attribute(b"valign", valign.as_bytes())?;
            }
        }
        if is_table && !hidden.cellspacing && !attrs.contains(local_name!("cellspacing")) {
            if let Some(DimensionValue::Numeric(spacing)) =
                value("border-spacing").and_then(|spacing| extract_dimension_value(spacing, false))
            {
                self.write_attribute(b"cellspacing", spacing.as_bytes())?;
            }
        }
        if (is_table || is_image)
            && !hidden.border
            && !attrs.contains(local_name!("border"))
            && value("border").is_some_and(|border| keyword(border, &["none", "0"]).is_some())
        {
            self.write_attribute(b"border", b"0")?;
        }
        Ok(())
    }

    /// Write ` name="value"` for a value that needs no escaping.
    fn write_attribute(&mut self, name: &[u8], value: &[u8]) -> Result<(), InlineError> {
        self.writer.write_all(b" ")?;
        self.writer.write_all(name)?;
        self.writer.write_all(b"=\"")?;
        self.writer.write_all(value)?;
        self.writer.write_all(b"\"")?;
        Ok(())
    }

    fn write_attributes(&mut self, text: &str) -> Result<(), InlineError> {
        write_attribute_value(&mut self.writer, text, self.escape_markup)
    }

    #[allow(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools
    )]
    fn start_elem(
        &mut self,
        name: &QualName,
        attrs: &Attributes,
        style_node_id: Option<NodeId>,
        minify_css: bool,
        attributes: AttributeConversions,
        keep_classes: bool,
        keep_ids: bool,
        templates: Option<&Templates>,
    ) -> Result<(), InlineError> {
        let html_name = match name.ns {
            ns!(html) => Some(name.local.clone()),
            _ => None,
        };
        self.variables.enter();
        let format = StyleFormat {
            minify: minify_css,
            escape_markup: self.escape_markup,
            keep_important: self.keep_important,
        };

        if self.parent().ignore_children {
            self.stack.push(ElemInfo {
                html_name,
                ignore_children: true,
                inlining_ignored: style_node_id.is_none(),
            });
            return Ok(());
        }

        // The map is detached from `self` while borrowed. An error aborts serialization, so only
        // the success path puts it back.
        let mut all_styles = std::mem::take(&mut self.styles);
        let mut styles =
            style_node_id.and_then(|node_id| all_styles.sorted(node_id, self.keep_important));

        // Attributes in kept template code take precedence over generated ones
        let mut hidden = HiddenAttributes::default();
        if let Some(templates) = templates.filter(|templates| templates.in_tags()) {
            for attr in &attrs.attributes {
                if let Some(found) = templates.hidden(&attr.name.local) {
                    hidden.merge(found);
                }
            }
            if hidden.style {
                styles = None;
            }
        }

        // Elements with `data-css-inline="ignore"` keep their URLs as written.
        let rewrite_urls_against = self
            .rewrite_urls_against
            .filter(|_| style_node_id.is_some());
        self.writer.write_all(b"<")?;
        self.writer.write_all(name.local.as_bytes())?;
        if let Some(class) = attrs.class.as_ref().filter(|_| keep_classes) {
            if let Some(block) = templates.and_then(|templates| templates.block(&class.value)) {
                self.writer.write_all(b" class=")?;
                self.writer.write_all(block.as_bytes())?;
            } else {
                self.writer.write_all(b" class=\"")?;
                self.write_attribute_value_with_templates(&class.value, templates)?;
                self.writer.write_all(b"\"")?;
            }
        }

        // Extract and write the HTML attributes that repeat CSS before styles is consumed.
        // Values are cascade-effective across the inline `style` and stylesheet; template code as
        // the `style` value holds its declarations.
        if let Some(html_name) = html_name.as_ref().filter(|_| attributes.any()) {
            let style_attr = attrs.get(local_name!("style")).map(|value| {
                templates
                    .and_then(|templates| templates.block(value))
                    .map_or(value, |code| unquote(code).1)
            });
            if supports_dimension_attrs(html_name) {
                let allow_percent = is_table_element(html_name);
                if attributes.width && !hidden.width && !attrs.contains(local_name!("width")) {
                    if let Some(dim) = effective_value(
                        style_attr.and_then(|s| find_inline_style_value(s, "width")),
                        styles.and_then(|s| find_style_value(s, "width")),
                    )
                    .and_then(|v| extract_dimension_value(v, allow_percent))
                    {
                        self.writer.write_all(b" width=\"")?;
                        dim.write_to(&mut self.writer)?;
                        self.writer.write_all(b"\"")?;
                    }
                }
                if attributes.height && !hidden.height && !attrs.contains(local_name!("height")) {
                    if let Some(dim) = effective_value(
                        style_attr.and_then(|s| find_inline_style_value(s, "height")),
                        styles.and_then(|s| find_style_value(s, "height")),
                    )
                    .and_then(|v| extract_dimension_value(v, allow_percent))
                    {
                        self.writer.write_all(b" height=\"")?;
                        dim.write_to(&mut self.writer)?;
                        self.writer.write_all(b"\"")?;
                    }
                }
            }
            if attributes.other {
                self.write_converted_attributes(html_name, attrs, hidden, style_attr, styles)?;
            }
        }

        // Template code as the `style` value, written after the inlined declarations
        let mut template_style = None;
        for attr in &attrs.attributes {
            if !keep_ids && attr.name.local == local_name!("id") {
                continue;
            }
            if let Some(templates) = templates {
                // Template code between attributes, or as an unquoted value, is written as is
                if let Some(block) = templates.block(&attr.name.local) {
                    self.writer.write_all(b" ")?;
                    self.writer.write_all(block.as_bytes())?;
                    continue;
                }
                if let Some(block) = templates.block(&attr.value) {
                    if attr.name.local == local_name!("style") && styles.is_some() {
                        template_style = Some(block);
                        continue;
                    }
                    self.write_attribute_name(&attr.name, Some(templates))?;
                    self.writer.write_all(b"=")?;
                    self.writer.write_all(block.as_bytes())?;
                    continue;
                }
            }
            self.write_attribute_name(&attr.name, templates)?;
            self.writer.write_all(b"=\"")?;
            if attr.name.local == local_name!("style") {
                if let Some(base) = rewrite_urls_against {
                    let mut css = std::mem::take(&mut self.css_buffer);
                    css.clear();
                    write_style_attribute_value(
                        &mut css,
                        &attr.value,
                        styles,
                        style_node_id.is_none(),
                        &mut self.style_buffer,
                        format,
                        &mut self.variables,
                    )?;
                    write_css_with_absolute_urls(&mut self.writer, &css, base, true)?;
                    self.css_buffer = css;
                } else {
                    write_style_attribute_value(
                        &mut self.writer,
                        &attr.value,
                        styles,
                        style_node_id.is_none(),
                        &mut self.style_buffer,
                        format,
                        &mut self.variables,
                    )?;
                }
                styles = None;
            } else if let Some(resolved) =
                rewrite_urls_against.and_then(|base| match (&attr.name.ns, &attr.name.local) {
                    (&ns!(), &local_name!("srcset")) => resolve_srcset(&attr.value, base),
                    (&ns!(), name) if is_url_attribute(name) => {
                        resolve_relative_url(&attr.value, base)
                    }
                    (&ns!(xlink), &local_name!("href")) => resolve_relative_url(&attr.value, base),
                    _ => None,
                })
            {
                self.write_attributes(&resolved)?;
            } else {
                self.write_attribute_value_with_templates(&attr.value, templates)?;
            }
            self.writer.write_all(b"\"")?;
        }
        if let Some(styles) = styles {
            if rewrite_urls_against.is_none() && template_style.is_none() {
                write_style_attribute(&mut self.writer, styles, format, &mut self.variables)?;
            } else {
                let mut css = std::mem::take(&mut self.css_buffer);
                css.clear();
                define_styles(styles, &mut self.variables);
                let (styles, important) = if template_style.is_some() && !format.keep_important {
                    styles.split_important()
                } else {
                    (styles, ElementStyles::default())
                };
                write_styles(&mut css, b"", styles, format, &mut self.variables)?;
                let important_start = css.len();
                write_styles(&mut css, b"", important, format, &mut self.variables)?;
                if !css.is_empty() {
                    let (inlined, important) = css.split_at(important_start);
                    self.write_merged_style(
                        inlined,
                        important,
                        template_style,
                        rewrite_urls_against,
                        minify_css,
                    )?;
                } else if let Some(template_style) = template_style {
                    self.writer.write_all(b" style=")?;
                    self.writer.write_all(template_style.as_bytes())?;
                }
                self.css_buffer = css;
            }
        }
        self.styles = all_styles;
        self.writer.write_all(b">")?;

        let ignore_children = name.ns == ns!(html)
            && matches!(
                name.local,
                local_name!("area")
                    | local_name!("base")
                    | local_name!("basefont")
                    | local_name!("bgsound")
                    | local_name!("br")
                    | local_name!("col")
                    | local_name!("embed")
                    | local_name!("frame")
                    | local_name!("hr")
                    | local_name!("img")
                    | local_name!("input")
                    | local_name!("keygen")
                    | local_name!("link")
                    | local_name!("meta")
                    | local_name!("param")
                    | local_name!("source")
                    | local_name!("track")
                    | local_name!("wbr")
            );

        self.stack.push(ElemInfo {
            html_name,
            ignore_children,
            inlining_ignored: style_node_id.is_none(),
        });

        Ok(())
    }

    fn end_elem(&mut self, name: &QualName) -> Result<(), InlineError> {
        self.variables.exit();
        let Some(info) = self.stack.pop() else {
            panic!("no ElemInfo")
        };
        if info.ignore_children {
            return Ok(());
        }

        self.writer.write_all(b"</")?;
        self.writer.write_all(name.local.as_bytes())?;
        self.writer.write_all(b">")?;
        Ok(())
    }

    fn write_text(&mut self, text: &str, templates: Option<&Templates>) -> Result<(), InlineError> {
        let parent = self.parent();
        let is_style = parent.html_name == Some(local_name!("style")) && !parent.inlining_ignored;
        let parent = &parent.html_name;
        let escape = !matches!(
            parent,
            Some(
                local_name!("style")
                    | local_name!("script")
                    | local_name!("xmp")
                    | local_name!("iframe")
                    | local_name!("noembed")
                    | local_name!("noframes")
                    | local_name!("plaintext")
                    | local_name!("noscript")
            ),
        );

        let mut rest = text;
        if let Some(templates) = templates {
            while let Some((before, block, after)) = templates.split_text(rest) {
                self.write_text_part(before, escape, is_style)?;
                self.writer.write_all(block.as_bytes())?;
                rest = after;
            }
        }
        self.write_text_part(rest, escape, is_style)
    }

    fn write_text_part(
        &mut self,
        text: &str,
        escape: bool,
        is_style: bool,
    ) -> Result<(), InlineError> {
        if escape {
            self.write_escaped(text)?;
        } else if let Some(base) = self.rewrite_urls_against.filter(|_| is_style) {
            write_css_with_absolute_urls(&mut self.writer, text.as_bytes(), base, false)?;
        } else {
            self.writer.write_all(text.as_bytes())?;
        }
        Ok(())
    }

    fn write_newline(&mut self) -> Result<(), InlineError> {
        self.writer.write_all(b"\n")?;
        Ok(())
    }

    fn write_at_rules_style(&mut self, at_rules: &str) -> Result<(), InlineError> {
        let at_rules = escape_style_end_tags(at_rules);
        self.writer.write_all(b"<style>")?;
        if let Some(base) = self.rewrite_urls_against {
            write_css_with_absolute_urls(&mut self.writer, at_rules.as_bytes(), base, false)?;
        } else {
            self.writer.write_all(at_rules.as_bytes())?;
        }
        self.writer.write_all(b"</style>")?;
        Ok(())
    }

    fn write_comment(
        &mut self,
        text: &str,
        templates: Option<&Templates>,
    ) -> Result<(), InlineError> {
        self.writer.write_all(b"<!--")?;
        let mut rest = text;
        if let Some(templates) = templates {
            while let Some((before, block, after)) = templates.split_text(rest) {
                self.writer.write_all(before.as_bytes())?;
                self.writer.write_all(block.as_bytes())?;
                rest = after;
            }
        }
        self.writer.write_all(rest.as_bytes())?;
        self.writer.write_all(b"-->")?;
        Ok(())
    }

    fn write_raw(&mut self, text: &str) -> Result<(), InlineError> {
        self.writer.write_all(text.as_bytes())?;
        Ok(())
    }

    fn write_doctype(&mut self, content: &str) -> Result<(), InlineError> {
        self.writer.write_all(b"<!DOCTYPE ")?;
        self.writer.write_all(content.as_bytes())?;
        self.writer.write_all(b">")?;
        Ok(())
    }
}

/// Write `</style` as `<\/style`, so that CSS from outside of a `<style>` tag cannot end one.
///
/// In CSS strings both mean the same.
fn escape_style_end_tags(css: &str) -> Cow<'_, str> {
    let bytes = css.as_bytes();
    let mut escaped = String::new();
    let mut last_end = 0;
    for start in memmem::find_iter(bytes, b"</") {
        let slash = start.saturating_add(1);
        if bytes
            .get(slash..slash.saturating_add(6))
            .is_some_and(|name| name.eq_ignore_ascii_case(b"/style"))
        {
            escaped.push_str(&css[last_end..slash]);
            escaped.push('\\');
            last_end = slash;
        }
    }
    if last_end == 0 {
        return Cow::Borrowed(css);
    }
    escaped.push_str(&css[last_end..]);
    Cow::Owned(escaped)
}

const STYLE_SEPARATOR: &[u8] = b": ";
const STYLE_SEPARATOR_MIN: &[u8] = b":";

/// How declarations are written into a `style` attribute.
#[derive(Clone, Copy)]
pub(crate) struct StyleFormat {
    pub(crate) minify: bool,
    /// Escape `&`, `<` and `>`. Off without template syntax: template code in attribute values
    /// stays as written only because these are not escaped.
    pub(crate) escape_markup: bool,
    /// Keep `!important` in declarations inlined from stylesheets.
    pub(crate) keep_important: bool,
}

#[inline]
pub(super) fn write_declaration<Wr: Write>(
    writer: &mut Wr,
    name: &str,
    value: &str,
    format: StyleFormat,
) -> Result<(), InlineError> {
    writer.write_all(name.as_bytes())?;
    if format.minify {
        writer.write_all(STYLE_SEPARATOR_MIN)?;
    } else {
        writer.write_all(STYLE_SEPARATOR)?;
    }
    write_declaration_value(writer, value, format.escape_markup)
}

/// Write a declaration value with its `!important` flag as ` !important`: some email clients drop
/// a declaration without the space, and a `style` attribute with an uppercase flag.
#[inline]
fn write_declaration_value<Wr: Write>(
    writer: &mut Wr,
    value: &str,
    escape_markup: bool,
) -> Result<(), InlineError> {
    let Some(value) = parser::strip_important(value) else {
        return write_value_bytes(writer, value.trim().as_bytes(), escape_markup);
    };
    write_value_bytes(writer, value.trim().as_bytes(), escape_markup)?;
    writer.write_all(b" !important")?;
    Ok(())
}

/// Write a declaration value for a double-quoted `style` attribute.
///
/// Strings are written single-quoted: a `'` inside a double-quoted string is escaped as `\'`,
/// and a literal `"` becomes `&quot;`, so neither ends the string nor the attribute.
#[inline]
pub(super) fn write_value_bytes<Wr: Write>(
    writer: &mut Wr,
    bytes: &[u8],
    escape_markup: bool,
) -> Result<(), InlineError> {
    // One copy per mode, so the loop without template syntax has no markup checks
    if escape_markup {
        write_value_bytes_impl::<Wr, true>(writer, bytes)
    } else {
        write_value_bytes_impl::<Wr, false>(writer, bytes)
    }
}

#[inline]
#[allow(clippy::arithmetic_side_effects)]
fn write_value_bytes_impl<Wr: Write, const ESCAPE_MARKUP: bool>(
    writer: &mut Wr,
    bytes: &[u8],
) -> Result<(), InlineError> {
    if memchr(b'"', bytes).is_none()
        && (!ESCAPE_MARKUP || memchr3(b'&', b'<', b'>', bytes).is_none())
    {
        return writer.write_all(bytes).map_err(Into::into);
    }
    let mut quote = None;
    let mut last_end = 0;
    let mut idx = 0;
    while idx < bytes.len() {
        let replacement: Option<&[u8]> = match (bytes[idx], quote) {
            (b'\\', Some(_)) if idx + 1 < bytes.len() => {
                let escaped = bytes[idx + 1];
                writer.write_all(&bytes[last_end..idx])?;
                if escaped == b'"' {
                    writer.write_all(b"&quot;")?;
                } else if escaped == b'\'' && quote == Some(b'"') {
                    writer.write_all(b"\\'")?;
                } else if let Some(entity) = markup_entity(escaped).filter(|_| ESCAPE_MARKUP) {
                    writer.write_all(b"\\")?;
                    writer.write_all(entity)?;
                } else {
                    writer.write_all(&bytes[idx..idx + 2])?;
                }
                idx += 2;
                last_end = idx;
                continue;
            }
            (b'"' | b'\'', None) => {
                quote = Some(bytes[idx]);
                Some(b"'")
            }
            (byte, Some(open)) if byte == open => {
                quote = None;
                Some(b"'")
            }
            (b'\'', Some(_)) => Some(b"\\'"),
            (b'"', _) => Some(b"&quot;"),
            (byte, _) if ESCAPE_MARKUP => markup_entity(byte),
            _ => None,
        };
        if let Some(replacement) = replacement {
            writer.write_all(&bytes[last_end..idx])?;
            writer.write_all(replacement)?;
            last_end = idx + 1;
        }
        idx += 1;
    }
    writer.write_all(&bytes[last_end..])?;
    Ok(())
}

macro_rules! push_or_update {
    ($style_buffer:expr, $length:expr, $name: expr, $value:expr, $format:expr) => {{
        if let Some(style) = $style_buffer.get_mut($length) {
            style.clear();
            write_declaration(style, &$name, $value, $format)?;
        } else {
            let value = $value.trim();
            let mut style = Vec::with_capacity(
                $name
                    .len()
                    .saturating_add(STYLE_SEPARATOR.len())
                    .saturating_add(value.len()),
            );
            write_declaration(&mut style, &$name, $value, $format)?;
            $style_buffer.push(style);
        };
        $length = $length.saturating_add(1);
    }};
}

/// The character reference for a byte that HTML serialization escapes in attribute values.
#[inline]
fn markup_entity(byte: u8) -> Option<&'static [u8]> {
    match byte {
        b'&' => Some(b"&amp;"),
        b'<' => Some(b"&lt;"),
        b'>' => Some(b"&gt;"),
        _ => None,
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn write_attribute_value<Wr: Write>(
    writer: &mut Wr,
    text: &str,
    escape_markup: bool,
) -> Result<(), InlineError> {
    if escape_markup {
        return write_attribute_value_escaping_markup(writer, text);
    }
    let bytes = text.as_bytes();
    let mut last_end = 0;

    // Scan for '&' (0x26), '"' (0x22), and 0xC2 (first byte of \u{00A0})
    for idx in memchr3_iter(b'&', b'"', 0xC2, bytes) {
        let (escaped, width): (&[u8], usize) = match bytes[idx] {
            b'&' => (b"&amp;", 1),
            b'"' => (b"&quot;", 1),
            // U+00A0 in UTF-8
            0xC2 if bytes.get(idx + 1) == Some(&0xA0) => (b"&nbsp;", 2),
            // False positive for 0xC2 not followed by 0xA0
            _ => continue,
        };
        writer.write_all(&bytes[last_end..idx])?;
        writer.write_all(escaped)?;
        last_end = idx + width;
    }
    writer.write_all(&bytes[last_end..])?;
    Ok(())
}

/// [`write_attribute_value`] that also escapes `<` and `>`.
#[allow(clippy::arithmetic_side_effects)]
fn write_attribute_value_escaping_markup<Wr: Write>(
    writer: &mut Wr,
    text: &str,
) -> Result<(), InlineError> {
    let bytes = text.as_bytes();
    if memchr3(b'&', b'"', 0xC2, bytes).is_none() && memchr2(b'<', b'>', bytes).is_none() {
        return writer.write_all(bytes).map_err(Into::into);
    }
    let mut last_end = 0;
    let mut idx = 0;
    while idx < bytes.len() {
        let (escaped, width): (&[u8], usize) = match bytes[idx] {
            b'"' => (b"&quot;", 1),
            // U+00A0 in UTF-8
            0xC2 if bytes.get(idx + 1) == Some(&0xA0) => (b"&nbsp;", 2),
            byte => {
                let Some(entity) = markup_entity(byte) else {
                    idx += 1;
                    continue;
                };
                (entity, 1)
            }
        };
        writer.write_all(&bytes[last_end..idx])?;
        writer.write_all(escaped)?;
        idx += width;
        last_end = idx;
    }
    writer.write_all(&bytes[last_end..])?;
    Ok(())
}

/// Write the value of an existing `style` attribute, merged with the element's inlined styles.
#[allow(clippy::too_many_arguments)]
fn write_style_attribute_value<Wr: Write, V: VariableScope>(
    writer: &mut Wr,
    value: &StrTendril,
    styles: Option<ElementStyles<'_>>,
    inlining_ignored: bool,
    style_buffer: &mut SmallVec<[Vec<u8>; 8]>,
    format: StyleFormat,
    variables: &mut V,
) -> Result<(), InlineError> {
    if let Some(new_styles) = styles {
        merge_styles(writer, value, new_styles, style_buffer, format, variables)
    } else if V::ENABLED
        && (contains_var(value.as_bytes()) || memmem::find(value.as_bytes(), b"--").is_some())
    {
        if inlining_ignored {
            // Inlining is ignored: the attribute stays as it is, but its
            // definitions apply to the descendants.
            write_attribute_value(writer, value, format.escape_markup)?;
            let mut css_parser = cssparser::Parser::new(value);
            let mut declaration_parser = parser::CSSDeclarationListParser;
            let declarations =
                cssparser::RuleBodyParser::new(&mut css_parser, &mut declaration_parser);
            for (name, value) in declarations.flatten() {
                variables.define(name.as_bytes(), value.as_bytes());
            }
            variables.finish_definitions();
            Ok(())
        } else {
            // No rule matched, but the attribute itself has variables to resolve.
            merge_styles(
                writer,
                value,
                ElementStyles::default(),
                style_buffer,
                format,
                variables,
            )
        }
    } else {
        write_attribute_value(writer, value, format.escape_markup)
    }
}

/// The quote around a quoted attribute value, or `"` for an unquoted one, and the value inside.
fn unquote(value: &str) -> (u8, &str) {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| {
            let inner = value.strip_prefix(quote)?.strip_suffix(quote)?;
            Some((quote as u8, inner))
        })
        .unwrap_or((b'"', value))
}

/// Whether an escaped `style` value ends with a `;` that ends its last declaration. `false` when
/// the `;` may belong to a CSS escape or a character reference, as an extra `;` is harmless.
fn ends_with_terminator(value: &str) -> bool {
    value.trim_end().strip_suffix(';').is_some_and(|rest| {
        let last = rest.rsplit(';').next().unwrap_or(rest);
        !last.ends_with('\\') && !last.contains('&')
    })
}

/// Write a `style` attribute for an element that has inlined styles but no `style` attribute.
fn write_style_attribute<Wr: Write, V: VariableScope>(
    writer: &mut Wr,
    styles: ElementStyles<'_>,
    format: StyleFormat,
    variables: &mut V,
) -> Result<(), InlineError> {
    define_styles(styles, variables);
    // The attribute opens with the first declaration that is written.
    if write_styles(writer, b" style=\"", styles, format, variables)? {
        writer.write_all(b"\"")?;
    }
    Ok(())
}

/// Record the custom properties that an element's inlined styles define.
fn define_styles<V: VariableScope>(styles: ElementStyles<'_>, variables: &mut V) {
    for (property, value) in styles.iter() {
        variables.define(property.as_bytes(), value.as_bytes());
    }
    variables.finish_definitions();
}

/// Write inlined declarations, with `start` before the first one. Returns whether any was written.
fn write_styles<Wr: Write, V: VariableScope>(
    writer: &mut Wr,
    start: &[u8],
    styles: ElementStyles<'_>,
    format: StyleFormat,
    variables: &mut V,
) -> Result<bool, InlineError> {
    let mut written = false;
    for (property, value) in styles.iter() {
        let prefix: &[u8] = if !written {
            start
        } else if format.minify {
            b";"
        } else {
            b""
        };
        let value = if format.keep_important {
            value
        } else {
            parser::strip_important(value).unwrap_or(value)
        };
        if variables.write_declaration(writer, prefix, property, value, format)? {
            written = true;
            if !format.minify {
                writer.write_all(b";")?;
            }
        }
    }
    Ok(written)
}

#[inline]
fn is_url_attribute(name: &LocalName) -> bool {
    matches!(
        *name,
        local_name!("href")
            | local_name!("src")
            | local_name!("poster")
            | local_name!("background")
    )
}

/// Resolve a relative URL against `base`, or `None` to keep the value as written.
fn resolve_relative_url(value: &str, base: &Url) -> Option<String> {
    let value = value.trim();
    // Template syntax and email merge tags (`*|TAG|*`, `[tag]`, `%%tag%%`, `${tag}`) are kept
    // for the engine that renders the output later.
    if value.is_empty()
        || value.starts_with(['#', '?', '[', '%', '$', '<'])
        || value.starts_with("*|")
        || ["{{", "{%", "<%"]
            .iter()
            .any(|marker| memmem::find(value.as_bytes(), marker.as_bytes()).is_some())
        || Url::parse(value) != Err(url::ParseError::RelativeUrlWithoutBase)
    {
        return None;
    }
    base.join(value).ok().map(String::from)
}

/// Resolve relative candidate URLs in a `srcset` value, or `None` if none changed.
///
/// Candidates are split as in the HTML image candidate grammar: a URL ends at whitespace,
/// commas trailing a URL separate candidates, and descriptors run to the next comma outside
/// parentheses.
fn resolve_srcset(value: &str, base: &Url) -> Option<String> {
    let mut output = String::new();
    let mut changed = false;
    let mut rest = value;
    loop {
        let separators = rest
            .find(|c: char| !c.is_ascii_whitespace() && c != ',')
            .unwrap_or(rest.len());
        output.push_str(&rest[..separators]);
        rest = &rest[separators..];
        if rest.is_empty() {
            break;
        }
        let url_end = rest
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let url = rest[..url_end].trim_end_matches(',');
        if let Some(resolved) = resolve_relative_url(url, base) {
            output.push_str(&resolved);
            changed = true;
        } else {
            output.push_str(url);
        }
        rest = &rest[url.len()..];
        if url.len() == url_end {
            let mut depth = 0_usize;
            let descriptors_end = rest
                .char_indices()
                .find(|&(_, c)| {
                    match c {
                        '(' => depth = depth.saturating_add(1),
                        ')' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    c == ',' && depth == 0
                })
                .map_or(rest.len(), |(idx, _)| idx);
            output.push_str(&rest[..descriptors_end]);
            rest = &rest[descriptors_end..];
        }
    }
    changed.then_some(output)
}

/// Write CSS, resolving relative URLs in `url()` values against `base`.
///
/// With `html_escaped`, `css` is an escaped attribute value: `&quot;` is a double quote, and
/// URLs are unescaped before resolving and escaped again after.
#[allow(clippy::arithmetic_side_effects)]
fn write_css_with_absolute_urls<Wr: Write>(
    writer: &mut Wr,
    css: &[u8],
    base: &Url,
    html_escaped: bool,
) -> Result<(), InlineError> {
    const QUOT: &[u8] = b"&quot;";
    let mut last_end = 0;
    let mut pos = 0;
    while pos < css.len() {
        // The URL value as `start..end`, its delimiter, and where scanning resumes.
        let (start, mut end, quote, next) = match css[pos] {
            b'\\' => {
                pos += 2;
                continue;
            }
            b'/' if css.get(pos + 1) == Some(&b'*') => {
                pos = skip_comment(css, pos, css.len());
                continue;
            }
            b'"' | b'\'' => {
                let quote = &css[pos..=pos];
                let Some(end) = css_string_end(css, pos + 1, quote) else {
                    pos = css.len();
                    continue;
                };
                if !follows_import(&css[..pos]) {
                    pos = end + 1;
                    continue;
                }
                (pos + 1, end, quote, end + 1)
            }
            b'&' if html_escaped && css[pos..].starts_with(QUOT) => {
                pos = css_string_end(css, pos + QUOT.len(), QUOT)
                    .map_or(css.len(), |end| end + QUOT.len());
                continue;
            }
            b'(' if pos >= 3
                && css[pos - 3..pos].eq_ignore_ascii_case(b"url")
                && (pos == 3 || !is_css_name_byte(css[pos - 4])) =>
            {
                let mut start = pos + 1;
                while css.get(start).is_some_and(u8::is_ascii_whitespace) {
                    start += 1;
                }
                let quote: &[u8] = if html_escaped && css[start..].starts_with(QUOT) {
                    QUOT
                } else if css
                    .get(start)
                    .is_some_and(|&byte| byte == b'"' || byte == b'\'')
                {
                    &css[start..=start]
                } else {
                    b""
                };
                start += quote.len();
                if quote.is_empty() {
                    let Some(end) = css_url_end(css, start) else {
                        pos += 1;
                        continue;
                    };
                    // Resume past the closing `)`.
                    (start, end, quote, end + 1)
                } else {
                    let Some(end) = css_string_end(css, start, quote) else {
                        pos += 1;
                        continue;
                    };
                    (start, end, quote, end + quote.len())
                }
            }
            _ => {
                pos += 1;
                continue;
            }
        };
        pos = next;
        if quote.is_empty() {
            while end > start && css[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
        }
        let value = &css[start..end];
        // CSS escapes are left as written: `\` is not a path separator here.
        if memchr(b'\\', value).is_some() {
            continue;
        }
        let Ok(value) = std::str::from_utf8(value) else {
            continue;
        };
        let resolved = if html_escaped && memchr(b'&', value.as_bytes()).is_some() {
            resolve_relative_url(&unescape_attribute_value(value), base)
        } else {
            resolve_relative_url(value, base)
        };
        if let Some(resolved) = resolved {
            writer.write_all(&css[last_end..start])?;
            let quote = if quote == QUOT {
                b'"'
            } else {
                quote.first().copied().unwrap_or(0)
            };
            write_css_url(writer, &resolved, quote, html_escaped)?;
            last_end = end;
        }
    }
    writer.write_all(&css[last_end..])?;
    Ok(())
}

/// Whether `css` ends with `@import` and optional whitespace.
fn follows_import(css: &[u8]) -> bool {
    let css = css.trim_ascii_end();
    css.len()
        .checked_sub(7)
        .is_some_and(|start| css[start..].eq_ignore_ascii_case(b"@import"))
}

/// Position of the closing `quote` of a CSS string starting at `pos`, or `None` if the string
/// is unterminated.
#[allow(clippy::arithmetic_side_effects)]
fn css_string_end(css: &[u8], mut pos: usize, quote: &[u8]) -> Option<usize> {
    while pos < css.len() {
        match css[pos] {
            b'\\' => pos += 2,
            b'\n' => return None,
            _ if css[pos..].starts_with(quote) => return Some(pos),
            _ => pos += 1,
        }
    }
    None
}

/// Position of the `)` closing an unquoted `url(` whose value starts at `pos`.
#[allow(clippy::arithmetic_side_effects)]
fn css_url_end(css: &[u8], mut pos: usize) -> Option<usize> {
    while pos < css.len() {
        match css[pos] {
            b'\\' => pos += 2,
            b')' => return Some(pos),
            _ => pos += 1,
        }
    }
    None
}

/// Decode the references that `write_attribute_value` produces.
fn unescape_attribute_value(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

/// Write a resolved URL into a `url()` value, escaping what would end it early.
///
/// `quote` is the string delimiter, or `0` for an unquoted value.
fn write_css_url<Wr: Write>(
    writer: &mut Wr,
    url: &str,
    quote: u8,
    html_escaped: bool,
) -> Result<(), InlineError> {
    let needs_escape = |byte: u8| {
        byte == b'\\'
            || if quote == 0 {
                matches!(byte, b'(' | b')' | b'"' | b'\'')
            } else {
                byte == quote
            }
    };
    let mut escaped = String::new();
    let url = if url.bytes().any(needs_escape) {
        for char in url.chars() {
            if u8::try_from(char).is_ok_and(needs_escape) {
                escaped.push('\\');
            }
            escaped.push(char);
        }
        escaped.as_str()
    } else {
        url
    };
    if html_escaped {
        write_attribute_value(writer, url, false)
    } else {
        writer.write_all(url.as_bytes())?;
        Ok(())
    }
}

#[inline]
fn is_css_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'\\') || !byte.is_ascii()
}

/// Merge a new set of styles into an current one, considering the rules of CSS precedence.
///
/// The merge process maintains the order of specificity and respects the `!important` rule in CSS.
#[allow(clippy::too_many_lines)]
fn merge_styles<Wr: Write, V: VariableScope>(
    writer: &mut Wr,
    current_style: &StrTendril,
    new_styles: ElementStyles<'_>,
    declarations_buffer: &mut SmallVec<[Vec<u8>; 8]>,
    format: StyleFormat,
    variables: &mut V,
) -> Result<(), InlineError> {
    // This function is designed with a focus on reusing existing allocations where possible
    // We start by parsing the current declarations in the "style" attribute
    let mut parser = cssparser::Parser::new(current_style);
    let mut declaration_parser = parser::CSSDeclarationListParser;
    let current_declarations = cssparser::RuleBodyParser::new(&mut parser, &mut declaration_parser);
    // We manually manage the length of our buffer. The buffer may contain slots used
    // in previous runs, and we want to access only the portion that we build in this iteration
    let mut parsed_declarations_count: usize = 0;
    for declaration in current_declarations {
        // Browsers drop invalid declarations and keep the rest
        let Ok((property, value)) = declaration else {
            continue;
        };
        let idx = parsed_declarations_count;
        parsed_declarations_count = parsed_declarations_count.saturating_add(1);
        let estimated_declaration_size = property
            .len()
            .saturating_add(STYLE_SEPARATOR.len())
            .saturating_add(value.len());
        // We store the existing style declarations in the buffer for later merging with new styles
        // If possible, we reuse existing slots in the buffer to avoid additional allocations
        if let Some(buffer) = declarations_buffer.get_mut(idx) {
            buffer.clear();
            buffer.reserve(estimated_declaration_size);
            write_declaration(buffer, &property, value, format)?;
        } else {
            let mut buffer = Vec::with_capacity(estimated_declaration_size);
            write_declaration(&mut buffer, &property, value, format)?;
            declarations_buffer.push(buffer);
        }
    }
    // Keep the number of current declarations to write them last as they have the precedence
    let current_declarations_count = parsed_declarations_count;
    // Next, we iterate over the new styles and merge them into our existing set
    // New rules will not override old ones unless they are marked as `!important`
    let sep = if format.minify {
        STYLE_SEPARATOR_MIN
    } else {
        STYLE_SEPARATOR
    };
    // Without `!important` in the output, declarations that had it are written last to win.
    // `new_styles` ends with them, so they take the end of the buffer.
    let mut important_start = None;
    for (property, value) in new_styles.iter() {
        match (
            parser::strip_important(value),
            declarations_buffer
                .iter_mut()
                .take(parsed_declarations_count)
                .find(|style| {
                    style
                        .get(..property.len())
                        .is_some_and(|name| parser::is_same_property(name, property.as_bytes()))
                        && style.get(property.len()..property.len().saturating_add(sep.len()))
                            == Some(sep)
                }),
        ) {
            // The new rule is `!important`. It replaces an existing rule with the same name, unless
            // that one is `!important` too.
            // Per CSS spec: inline `!important` takes precedence over stylesheet `!important`
            (Some(value), existing) => {
                if let Some(buffer) = existing {
                    // Written from `&str` values, so it is UTF-8
                    let inline_important = std::str::from_utf8(buffer)
                        .ok()
                        .and_then(parser::strip_important)
                        .is_some();
                    if inline_important {
                        continue;
                    }
                    // An empty slot is not written
                    buffer.clear();
                }
                if !format.keep_important {
                    important_start.get_or_insert(parsed_declarations_count);
                }
                push_or_update!(
                    declarations_buffer,
                    parsed_declarations_count,
                    property,
                    value,
                    format
                );
                // `push_or_update!` increments `parsed_declarations_count`, so subtract 1
                // to get the slot that was just written and append the `!important` suffix.
                if format.keep_important {
                    if let Some(buf) =
                        declarations_buffer.get_mut(parsed_declarations_count.saturating_sub(1))
                    {
                        buf.extend_from_slice(b" !important");
                    }
                }
            }
            // There's no existing rule with the same name, and the new rule is not `!important`
            // In this case, we just add the new rule as-is
            (None, None) => push_or_update!(
                declarations_buffer,
                parsed_declarations_count,
                property,
                value,
                format
            ),
            // Rule exists and the new one is not `!important` - leave the existing rule as-is and
            // ignore the new one.
            (None, Some(_)) => {}
        }
    }

    let important_start = important_start.unwrap_or(parsed_declarations_count);
    let ranges = [
        // First, write the new rules
        current_declarations_count..important_start,
        // Then, write the current rules
        0..current_declarations_count,
        // Last, the new rules that win over the current ones
        important_start..parsed_declarations_count,
    ];
    for range in ranges.clone() {
        for declaration in &declarations_buffer[range] {
            variables.define_merged(declaration, sep.len());
        }
    }
    variables.finish_definitions();
    let mut first = true;
    for range in ranges {
        for declaration in declarations_buffer[range]
            .iter()
            .filter(|declaration| !declaration.is_empty())
        {
            let prefix: &[u8] = if first { b"" } else { b";" };
            if variables.write_merged(writer, prefix, declaration, sep.len())? {
                first = false;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::html::{CssVariables, DocumentStyleMap, InliningMode};
    use test_case::test_case;

    use super::{AttributeConversions, Document};

    fn serialize_body(body: &str) -> String {
        let html = format!("<html><head></head><body>{body}</body></html>");
        let doc = Document::parse_with_options(&html, 0, InliningMode::Document);
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            true,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        let output = String::from_utf8(buffer).expect("Valid UTF-8");
        output
            .strip_prefix("<html><head></head><body>")
            .and_then(|rest| rest.strip_suffix("</body></html>"))
            .expect("Unexpected document shape")
            .to_string()
    }

    #[test_case("", ""; "empty")]
    #[test_case("plain text", "plain text"; "nothing to escape")]
    #[test_case("&amp;", "&amp;"; "ampersand")]
    #[test_case("&lt;", "&lt;"; "less than")]
    #[test_case("&gt;", "&gt;"; "greater than")]
    #[test_case("&nbsp;", "&nbsp;"; "non-breaking space")]
    #[test_case("\"'", "\"'"; "quotes untouched")]
    #[test_case("&amp;abc", "&amp;abc"; "escape at start")]
    #[test_case("abc&gt;", "abc&gt;"; "escape at end")]
    #[test_case("&amp;&lt;&gt;&nbsp;&nbsp;&amp;", "&amp;&lt;&gt;&nbsp;&nbsp;&amp;"; "consecutive")]
    #[test_case("é&amp;ü", "é&amp;ü"; "multibyte neighbours")]
    #[test_case("¡&nbsp;¡", "¡&nbsp;¡"; "other 0xC2 lead bytes")]
    #[test_case("à", "à"; "0xA0 continuation byte")]
    #[test_case("Âà", "Âà"; "0xC3 0x82 then 0xC3 0xA0")]
    #[test_case(
        "Lorem ipsum dolor sit amet, consectetur &amp; adipiscing elit &lt;sed&gt; do eiusmod tempor&nbsp;€",
        "Lorem ipsum dolor sit amet, consectetur &amp; adipiscing elit &lt;sed&gt; do eiusmod tempor&nbsp;€";
        "long mixed"
    )]
    fn test_escape_text(input: &str, expected: &str) {
        assert_eq!(
            serialize_body(&format!("<p>{input}</p>")),
            format!("<p>{expected}</p>")
        );
    }

    #[test_case("", ""; "empty")]
    #[test_case("plain", "plain"; "nothing to escape")]
    #[test_case("&amp;", "&amp;"; "ampersand")]
    #[test_case("&quot;", "&quot;"; "double quote")]
    #[test_case("&nbsp;", "&nbsp;"; "non-breaking space")]
    #[test_case("&lt;&gt;'", "<>'"; "angle brackets and single quote untouched")]
    #[test_case("&amp;abc", "&amp;abc"; "escape at start")]
    #[test_case("abc&quot;", "abc&quot;"; "escape at end")]
    #[test_case("&amp;&quot;&nbsp;&nbsp;&amp;", "&amp;&quot;&nbsp;&nbsp;&amp;"; "consecutive")]
    #[test_case("é&amp;ü", "é&amp;ü"; "multibyte neighbours")]
    #[test_case("¡&nbsp;¡", "¡&nbsp;¡"; "other 0xC2 lead bytes")]
    #[test_case("à", "à"; "0xA0 continuation byte")]
    fn test_escape_attribute(input: &str, expected: &str) {
        assert_eq!(
            serialize_body(&format!("<p data-foo=\"{input}\"></p>")),
            format!("<p data-foo=\"{expected}\"></p>")
        );
    }

    #[test_case("script"; "script")]
    #[test_case("style"; "style")]
    #[test_case("xmp"; "xmp")]
    fn test_raw_text_untouched(tag: &str) {
        let body = format!("<{tag}>a & b < c > d \" \u{00A0} é</{tag}>");
        assert_eq!(serialize_body(&body), body);
    }

    #[test]
    fn test_serialize() {
        let doc = Document::parse_with_options(
            "<html><head><style>h1 { color:blue; }</style><style>h1 { color:red }</style></head>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            true,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(buffer, b"<html><head><style>h1 { color:blue; }</style><style>h1 { color:red }</style></head><body></body></html>");
    }

    #[test]
    fn test_skip_style_tags() {
        let doc = Document::parse_with_options(
            "<html><head><style>h1 { color:blue; }</style><style>h1 { color:red }</style></head>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            false,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(buffer, b"<html><head></head><body></body></html>");
    }

    #[test]
    fn test_escaped() {
        let doc = Document::parse_with_options(
            "<!DOCTYPE html><html><head><title>& < > \u{a0}</title></head><body></body></html>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            false,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(buffer, b"<!DOCTYPE html><html><head><title>&amp; &lt; &gt; &nbsp;</title></head><body></body></html>");
    }

    #[test]
    fn test_untouched_style() {
        let doc = Document::parse_with_options(
            "<html><body><p style=\"color:blue;\"></p></body></html>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            false,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(
            buffer,
            b"<html><head></head><body><p style=\"color:blue;\"></p></body></html>"
        );
    }

    #[test]
    fn test_attributes() {
        let doc = Document::parse_with_options(
            "<!DOCTYPE html><html><head></head><body data-foo='& \u{a0} \"'></body></html>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            false,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(buffer, b"<!DOCTYPE html><html><head></head><body data-foo=\"&amp; &nbsp; &quot;\"></body></html>");
    }

    #[test]
    fn test_class_attribute_escaped() {
        let doc = Document::parse_with_options(
            "<!DOCTYPE html><html><head></head><body class='\"><img src=x onerror=alert(1)> &amp; \u{a0}'></body></html>",
            0,
            InliningMode::Document,
        );
        let mut buffer = Vec::new();
        doc.serialize(
            &mut buffer,
            DocumentStyleMap::default(),
            false,
            false,
            false,
            None,
            InliningMode::Document,
            AttributeConversions::default(),
            true,
            true,
            true,
            None,
            CssVariables::Keep,
        )
        .expect("Should not fail");
        assert_eq!(buffer, b"<!DOCTYPE html><html><head></head><body class=\"&quot;><img src=x onerror=alert(1)> &amp; &nbsp;\"></body></html>");
    }
}
