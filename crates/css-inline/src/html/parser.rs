use super::{
    attributes::{should_ignore, Class},
    document::Document,
    node::{ElementData, Node, NodeData, NodeId, Text},
    templates::{self, TemplateDelimiters, Templates},
};
use html5ever::{
    expanded_name, local_name, ns,
    tendril::{StrTendril, TendrilSink},
    tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink},
    Attribute, QualName,
};
use std::{
    borrow::Cow,
    cell::{Ref, RefCell},
};

#[derive(Debug, Copy, Clone)]
pub(crate) enum InliningMode {
    /// Parse the input as a full HTML document.
    Document,
    /// Parse the input as an HTML fragment.
    Fragment,
}

/// Parse input HTML into a document.
pub(crate) fn parse_with_options<'i>(
    html: &'i str,
    preallocate_node_capacity: usize,
    mode: InliningMode,
    delimiters: Option<&TemplateDelimiters>,
) -> Document<'i> {
    // Template code is parsed as placeholders, so the parser cannot move or escape it
    let (input, templates) =
        match delimiters.and_then(|delimiters| templates::mask(html, delimiters)) {
            Some(masked) => (StrTendril::from(masked.html), Some(masked.templates)),
            None => (StrTendril::from_slice(html), None),
        };
    let sink = Sink {
        document: RefCell::new(Document::with_capacity(html, preallocate_node_capacity)),
        input: input.clone(),
        templates,
    };
    let options = html5ever::ParseOpts::default();
    // The input is already a `str`, so it skips html5ever's UTF-8 decoder
    match mode {
        InliningMode::Document => html5ever::parse_document(sink, options).one(input),
        InliningMode::Fragment => {
            // A `<template>` context accepts every element a fragment may start with, such as
            // `<tr>` or `<td>`, which other contexts drop.
            let mut document = html5ever::parse_fragment(
                sink,
                options,
                QualName::new(None, ns!(html), local_name!("template")),
                vec![],
                false,
            )
            .one(input);
            let document_id = NodeId::document_id();
            let context_element_id = NodeId::new(
                document_id
                    .get()
                    // The first one is a node representing the context element passed above, then
                    // the second one is the "html" element.
                    .checked_add(2)
                    .expect("Document id is too small to overflow"),
            );
            document.reparent_children(context_element_id, document_id);
            document
        }
    }
}

/// Longest copied text that is still compared with the input to join it with the next chunk.
/// The bound keeps the comparison cheap for text the parser rewrote, such as `\r\n` line breaks.
const MAX_COPIED_PREFIX: usize = 64;

/// Intermediary structure for parsing an HTML document.
/// It takes care of creating and appending nodes to the document as the parsing progresses.
struct Sink<'i> {
    /// An HTML document that is being parsed.
    document: RefCell<Document<'i>>,
    /// The parser's input. Text chunks are slices of it unless the parser rewrote them.
    input: StrTendril,
    /// Template blocks the input holds as placeholders.
    templates: Option<Templates>,
}

impl<'i> Sink<'i> {
    /// The input range holding `existing` followed by `text`, if both are written there in a row.
    ///
    /// The parser splits text at every line break, so joining ranges avoids copying the text.
    fn input_range_after(&self, existing: &str, text: &str) -> Option<Text> {
        let input = self.input.as_bytes();
        // A slice of the input is already in place, so only the other side is compared
        let start = if let Some(start) = self.offset_in_input(existing) {
            let end = start.checked_add(existing.len())?;
            if !input.get(end..)?.starts_with(text.as_bytes()) {
                return None;
            }
            start
        } else if existing.len() <= MAX_COPIED_PREFIX {
            // Chunks of up to 8 bytes, such as a single line break, are stored outside the input,
            // so a text node starting with short lines is a copy and is compared byte by byte
            let start = self.offset_in_input(text)?.checked_sub(existing.len())?;
            if !input[start..].starts_with(existing.as_bytes()) {
                return None;
            }
            start
        } else {
            return None;
        };
        Some(Text::Input {
            start: u32::try_from(start).ok()?,
            len: u32::try_from(existing.len().checked_add(text.len())?).ok()?,
        })
    }

    /// The text of a chunk, as an input range if the parser kept it as written.
    fn text(&self, chunk: StrTendril) -> Text {
        match self
            .offset_in_input(&chunk)
            .and_then(|start| u32::try_from(start).ok())
        {
            Some(start) => Text::Input {
                start,
                len: chunk.len32(),
            },
            None => Text::Owned(chunk),
        }
    }

    /// Append a chunk to the text of an existing text node.
    fn append_text(&self, existing: &mut Text, chunk: &StrTendril) {
        let current = existing.as_str(&self.input);
        if let Some(joined) = self.input_range_after(current, chunk) {
            *existing = joined;
            return;
        }
        match existing {
            Text::Owned(text) => text.push_tendril(chunk),
            Text::Input { .. } => {
                let mut text = StrTendril::from_slice(current);
                text.push_tendril(chunk);
                *existing = Text::Owned(text);
            }
        }
    }

    /// Where `text` starts in the input, if it is a slice of it.
    fn offset_in_input(&self, text: &str) -> Option<usize> {
        let offset = (text.as_ptr() as usize).checked_sub(self.input.as_ptr() as usize)?;
        (offset < self.input.len()).then_some(offset)
    }

    /// Push a new node into the document.
    fn push_node(&self, data: NodeData) -> NodeId {
        self.document.borrow_mut().push_node(data)
    }

    fn push_element(
        &self,
        name: QualName,
        attributes: Vec<Attribute>,
        inlining_ignored: bool,
    ) -> NodeId {
        let mut document = self.document.borrow_mut();
        // Index `id` and `class` under the id the node is about to get, so the attributes are
        // read in place instead of being copied out before the move
        let node_id = NodeId::new(document.nodes.len());
        for attr in &attributes {
            if attr.name.local == local_name!("id") {
                document.index_by_id(&attr.value, node_id);
            } else if attr.name.local == local_name!("class") {
                document.index_by_classes(&attr.value, node_id);
            }
        }
        let pushed = document.push_node(NodeData::Element {
            element: Box::new(ElementData::new(name, attributes)),
            inlining_ignored,
        });
        debug_assert_eq!(pushed, node_id);
        document.push_element_id(node_id);
        document.index_by_tag(node_id);
        node_id
    }

    fn push_text(&self, chunk: StrTendril) -> NodeId {
        let text = self.text(chunk);
        self.push_node(NodeData::Text { text })
    }

    fn push_comment(&self, text: StrTendril) -> NodeId {
        self.push_node(NodeData::Comment { text })
    }

    fn push_doctype(&self, content: StrTendril) -> NodeId {
        self.push_node(NodeData::Doctype { content })
    }

    /// Append a new node or text to the document.
    fn append_impl<P, A>(&self, child: NodeOrText<NodeId>, previous: P, append: A)
    where
        P: FnOnce(&mut Document<'i>) -> Option<NodeId>,
        A: FnOnce(&mut Document<'i>, NodeId),
    {
        let new_node = match child {
            NodeOrText::AppendText(text) => {
                // If the previous node is a text node, append to it.
                // Otherwise create a new text node.
                let Some(id) = previous(&mut self.document.borrow_mut()) else {
                    let new_node = self.push_text(text);
                    append(&mut self.document.borrow_mut(), new_node);
                    return;
                };
                if let Node {
                    data: NodeData::Text { text: existing },
                    ..
                } = &mut self.document.borrow_mut()[id]
                {
                    self.append_text(existing, &text);
                    return;
                }
                self.push_text(text)
            }
            NodeOrText::AppendNode(node) => node,
        };

        append(&mut self.document.borrow_mut(), new_node);
    }
}

/// Append a quoted `DOCTYPE` identifier. It cannot hold both kinds of quotes.
fn push_doctype_identifier(content: &mut StrTendril, identifier: &str) {
    let quote = if identifier.contains('"') { '\'' } else { '"' };
    content.push_char(' ');
    content.push_char(quote);
    content.push_slice(identifier);
    content.push_char(quote);
}

impl<'i> TreeSink for Sink<'i> {
    type Handle = NodeId;
    type Output = Document<'i>;
    type ElemName<'a>
        = Ref<'a, QualName>
    where
        Self: 'a;

    fn finish(self) -> Document<'i> {
        let mut document = self.document.into_inner();
        // The node list outlives parsing, and its growth can leave half of it unused
        document.nodes.shrink_to_fit();
        // With template code masked, text ranges point into the masked input
        if self.templates.is_some() {
            document.masked_input = Some(self.input);
        }
        document.templates = self.templates;
        document
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> NodeId {
        NodeId::document_id()
    }

    fn elem_name<'a>(&'a self, target: &NodeId) -> Self::ElemName<'a> {
        let document = self.document.borrow();
        let node = Ref::map(document, |document| &document[*target]);
        let element = Ref::map(node, |node| node.as_element().expect("Not an element"));
        Ref::map(element, |element| &element.name)
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        _flags: ElementFlags,
    ) -> NodeId {
        // Determine if we should ignore inlining for this element based on its attributes
        let inlining_ignored = should_ignore(&attrs);

        // Determine if the element is a `style` element or a linked stylesheet (`link` with `rel="stylesheet"`).
        // Browsers apply rules from SVG `style` elements to the whole document.
        let (is_style, is_stylesheet) = {
            // If inlining is ignored, we consider neither to be true.
            if inlining_ignored {
                (false, false)
            } else if name.expanded() == expanded_name!(html "style")
                || name.expanded() == expanded_name!(svg "style")
            {
                (true, false)
            } else if name.expanded() == expanded_name!(html "link") {
                let mut rel_stylesheet = false;
                let mut href_non_empty = false;
                for attr in &attrs {
                    if attr.name.local == local_name!("rel")
                        && attr.value.eq_ignore_ascii_case("stylesheet")
                    {
                        rel_stylesheet = true;
                    }
                    // Skip links with blank `href` attributes
                    if attr.name.local == local_name!("href") && !attr.value.trim_ascii().is_empty()
                    {
                        href_non_empty = true;
                    }
                    if rel_stylesheet && href_non_empty {
                        break;
                    }
                }
                (false, rel_stylesheet && href_non_empty)
            } else {
                (false, false)
            }
        };
        let element = self.push_element(name, attrs, inlining_ignored);
        // Collect `style` tags and linked stylesheets separately to use them for CSS inlining later.
        if is_style {
            self.document.borrow_mut().add_style(element);
        }
        if is_stylesheet {
            self.document.borrow_mut().add_linked_stylesheet(element);
        }
        element
    }

    fn create_comment(&self, text: StrTendril) -> NodeId {
        if let Some(block) = self
            .templates
            .as_ref()
            .and_then(|templates| templates.block(&text))
        {
            return self.push_node(NodeData::Template {
                text: StrTendril::from_slice(block),
            });
        }
        self.push_comment(text)
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> NodeId {
        unreachable!("HTML parsing never creates processing instructions")
    }

    /// Append a node as the last child of the given node.
    fn append(&self, &parent: &NodeId, child: NodeOrText<NodeId>) {
        self.append_impl(
            child,
            |document| document[parent].last_child,
            |document, new_node| document.append(parent, new_node),
        );
    }

    fn append_based_on_parent_node(
        &self,
        element: &NodeId,
        prev_element: &NodeId,
        child: NodeOrText<NodeId>,
    ) {
        if self.document.borrow()[*element].parent.is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    /// Append a `DOCTYPE` element to the `Document` node.
    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        // The identifiers decide between standards and quirks mode, so they are kept
        let mut content = name;
        if !public_id.is_empty() {
            content.push_slice(" PUBLIC");
            push_doctype_identifier(&mut content, &public_id);
        } else if !system_id.is_empty() {
            content.push_slice(" SYSTEM");
        }
        if !system_id.is_empty() {
            push_doctype_identifier(&mut content, &system_id);
        }
        let node = self.push_doctype(content);
        self.document
            .borrow_mut()
            .append(NodeId::document_id(), node);
    }

    fn get_template_contents(&self, &target: &NodeId) -> NodeId {
        target
    }

    /// Do two handles refer to the same node?
    fn same_node(&self, x: &NodeId, y: &NodeId) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    /// Append a node as the sibling immediately before the given node.
    fn append_before_sibling(&self, &sibling: &NodeId, child: NodeOrText<NodeId>) {
        self.append_impl(
            child,
            |document| document[sibling].previous_sibling,
            |document, node| document.insert_before(sibling, node),
        );
    }

    /// Add each attribute to the given element, if no attribute with that name already exists.
    fn add_attrs_if_missing(&self, &target: &NodeId, attrs: Vec<Attribute>) {
        let mut document = self.document.borrow_mut();
        let element = document[target].as_element_mut().expect("not an element");
        let attributes = &mut element.attributes;
        let mut id_value = None;
        let mut class_value = None;
        for attr in attrs {
            if attr.name.local == local_name!("class") {
                if attributes.class.is_none() {
                    class_value = Some(attr.value.clone());
                    attributes.class = Some(Class::new(attr.value));
                }
            } else if !attributes
                .attributes
                .iter()
                .any(|entry| entry.name == attr.name)
            {
                if attr.name.local == local_name!("id") {
                    id_value = Some(attr.value.clone());
                }
                attributes.attributes.push(attr);
            }
        }
        if let Some(id) = &id_value {
            document.index_by_id(id, target);
        }
        if let Some(class) = &class_value {
            document.index_by_classes(class, target);
        }
    }

    /// Detach the given node from its parent.
    fn remove_from_parent(&self, &target: &NodeId) {
        self.document.borrow_mut().detach(target);
    }

    /// Remove all the children from node and append them to `new_parent`.
    fn reparent_children(&self, node: &NodeId, new_parent: &NodeId) {
        self.document
            .borrow_mut()
            .reparent_children(*node, *new_parent);
    }
}
