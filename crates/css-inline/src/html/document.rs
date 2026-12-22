use super::{
    attributes::{hash_class_name, is_selector_whitespace},
    element::Element,
    iter::{select, Select},
    node::{ElementData, Node, NodeData, NodeId, Text},
    parser,
    selectors::{ParseError, Selector},
    serializer::{serialize_to, AttributeConversions},
    templates::{TemplateDelimiters, Templates},
    variables::{contains_var, CssVariables},
    InliningMode,
};
use crate::{html::DocumentStyleMap, InlineError, Url};
use html5ever::{local_name, tendril::StrTendril, LocalName};
use rustc_hash::FxHashMap;
use selectors::{context::SelectorCaches, parser::Component};
use smallvec::SmallVec;
use std::{
    borrow::Cow,
    cell::{Cell, OnceCell},
    fmt,
    fmt::Formatter,
    io::Write,
    iter::successors,
};

/// Minimum input size (bytes) to build element indexes.
/// For smaller inputs, linear scan is faster than hash map operations.
const INDEX_SIZE_THRESHOLD: usize = 1024;

/// HTML document representation.
///
/// A `Document` holds a collection of nodes, with each node representing an HTML element.
/// Nodes are interconnected to form a tree-like structure, mimicking the HTML DOM tree.
/// The struct also keeps track of nodes that contain CSS styles or refer to CSS stylesheets.
///
/// Here is an example of how nodes within a `Document` could be arranged:
///
/// ```text
///                    Document
///                       ↓
///                      [N1]
///                     /   \
///                    /     \
///                   /       \
///                  /         \
///                 /           \
///               [N2]<->[N3]<->[N4]
///               /  \          /   \
///              /    \        /     \
///            [N5]<->[N6]   [N7]<->[N8]
/// ```
///
/// Each Node within the `Document` is interconnected with its siblings, and has a parent-child
/// relationship with its descendants.
pub(crate) struct Document<'i> {
    /// The input HTML, which holds the text of text nodes the parser kept as written.
    pub(crate) input: &'i str,
    /// The parser's input when template code was masked: text node ranges point into it.
    pub(crate) masked_input: Option<StrTendril>,
    pub(crate) nodes: Vec<Node>,
    /// Ids of Element nodes & caches for their nth index selectors.
    pub(crate) elements: Vec<NodeId>,
    /// Names and attributes of elements, indexed by `NodeData::Element::element`.
    pub(crate) element_data: Vec<ElementData>,
    /// Ids of `style` nodes.
    styles: Vec<NodeId>,
    /// Ids of `link` nodes, specifically those with the `rel` attribute value set as `stylesheet`.
    /// They represent the locations (URLs) of all linked stylesheet resources in the document.
    linked_stylesheets: Vec<NodeId>,
    /// Ids of `style` and `link` nodes kept as written, as their `media` does not apply.
    kept_stylesheets: Vec<NodeId>,
    /// Whether element indexes are enabled for this document.
    use_indexes: bool,
    /// Index: ID attribute value -> `NodeId`s with that ID.
    /// IDs should be unique, but browsers style every duplicate; one is stored inline.
    /// ID, class, and tag indexes are keyed by `name_key`, so names are not interned.
    by_id: FxHashMap<u64, SmallVec<[NodeId; 1]>>,
    /// Index: class name -> list of `NodeId`s with that class.
    by_class: FxHashMap<u64, Vec<NodeId>>,
    /// Index: tag name -> list of `NodeId`s with that tag.
    by_tag: FxHashMap<u64, Vec<NodeId>>,
    /// Index: attribute name -> list of `NodeId`s with that attribute.
    /// Built on first use, as attribute selectors are rare in emails.
    by_attribute: OnceCell<FxHashMap<LocalName, Vec<NodeId>>>,
    /// Names on the ancestor elements of each node, indexed by `NodeId`.
    /// Built on first use, once enough candidates asked for it to pay for a tree pass.
    ancestor_names: OnceCell<Vec<NameSet>>,
    /// Candidates checked before `ancestor_names` was built.
    ancestor_demand: Cell<usize>,
    /// Template code the parser saw as placeholders.
    pub(crate) templates: Option<Templates>,
    /// Template syntax is set: template code is protected, so attribute values can be escaped.
    pub(crate) escape_markup: bool,
}

impl fmt::Debug for Document<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("nodes", &self.nodes)
            .field("element_data", &self.element_data)
            .field("styles", &self.styles)
            .field("linked_stylesheets", &self.linked_stylesheets)
            .finish_non_exhaustive()?;
        Ok(())
    }
}

impl<'i> Document<'i> {
    #[cfg(test)]
    pub(crate) fn parse_with_options(
        html: &'i str,
        preallocate_node_capacity: usize,
        mode: InliningMode,
    ) -> Document<'i> {
        parser::parse_with_options(html, preallocate_node_capacity, mode, None)
    }

    pub(crate) fn parse_with_templates(
        html: &'i str,
        preallocate_node_capacity: usize,
        mode: InliningMode,
        templates: Option<&TemplateDelimiters>,
    ) -> Document<'i> {
        let mut document =
            parser::parse_with_options(html, preallocate_node_capacity, mode, templates);
        document.escape_markup = templates.is_some();
        document
    }

    pub(super) fn with_capacity(input: &'i str, capacity: usize) -> Self {
        // Usually there are a lot of nodes, hence, reserve space for them and the two below
        let mut nodes = Vec::with_capacity(capacity.saturating_add(2));
        // Dummy node at index 0 so that other indices fit in NonZero
        nodes.push(Node::new(NodeData::Document));
        nodes.push(Node::new(NodeData::Document));
        // Only build indexes for larger documents where the lookup benefit outweighs overhead
        let use_indexes = input.len() >= INDEX_SIZE_THRESHOLD;
        Document {
            input,
            nodes,
            elements: Vec::with_capacity(capacity),
            // Grown on demand: reserving it from the node estimate raises the peak memory of
            // small documents
            element_data: Vec::new(),
            styles: Vec::new(),
            linked_stylesheets: Vec::new(),
            kept_stylesheets: Vec::new(),
            use_indexes,
            by_id: FxHashMap::default(),
            by_class: FxHashMap::default(),
            by_tag: FxHashMap::default(),
            by_attribute: OnceCell::new(),
            ancestor_names: OnceCell::new(),
            ancestor_demand: Cell::new(0),
            templates: None,
            masked_input: None,
            escape_markup: false,
        }
    }

    #[inline]
    pub(super) fn as_element(&self, node_id: NodeId) -> Option<Element<'_>> {
        self.element_data(node_id)
            .map(|element| Element::new(self, node_id, element))
    }

    /// Name and attributes of `node_id`, if it is an element.
    #[inline]
    pub(crate) fn element_data(&self, node_id: NodeId) -> Option<&ElementData> {
        if let NodeData::Element { element, .. } = self[node_id].data {
            Some(&self.element_data[element as usize])
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn element_data_mut(&mut self, node_id: NodeId) -> Option<&mut ElementData> {
        if let NodeData::Element { element, .. } = self[node_id].data {
            Some(&mut self.element_data[element as usize])
        } else {
            None
        }
    }

    /// Store an element's name and attributes, returning their position.
    #[inline]
    pub(super) fn push_element_data(&mut self, element: ElementData) -> u32 {
        let index = u32::try_from(self.element_data.len()).expect("Too many elements");
        self.element_data.push(element);
        index
    }

    /// The text that `Text::Input` ranges point into.
    #[inline]
    pub(crate) fn text_input(&self) -> &str {
        self.masked_input.as_deref().unwrap_or(self.input)
    }

    /// Add a new `style` element node.
    pub(super) fn add_style(&mut self, node: NodeId) {
        self.styles.push(node);
    }

    /// Iterator over blocks of CSS defined inside `style` tags.
    pub(crate) fn styles(&self) -> impl Iterator<Item = (NodeId, Cow<'_, str>)> + '_ {
        self.style_contents().map(|(node_id, css)| match css {
            StyleContent::Text(text) => (node_id, Cow::Borrowed(text.as_str(self.text_input()))),
            StyleContent::Joined(css) => (node_id, Cow::Owned(css)),
        })
    }

    /// The text of each `style` tag, sharing its buffer with the document or the input.
    pub(crate) fn style_texts(&self) -> impl Iterator<Item = (NodeId, Text)> + '_ {
        self.style_contents().map(|(node_id, css)| match css {
            StyleContent::Text(text) => (node_id, text.clone()),
            StyleContent::Joined(css) => (node_id, Text::Owned(StrTendril::from(css))),
        })
    }

    /// `style` nodes whose CSS is not collected, as they start with another node, such as a
    /// comment inside `<svg>`.
    pub(crate) fn uncollected_styles(&self) -> Vec<NodeId> {
        self.styles
            .iter()
            .copied()
            .filter(|node_id| {
                self[*node_id].first_child.is_some_and(|first| {
                    !matches!(
                        self[first].data,
                        NodeData::Text { .. } | NodeData::Template { .. }
                    )
                }) && self.has_uncollected_css(*node_id)
            })
            .collect()
    }

    /// Whether a `style` node has CSS that is not collected: text after another node, such as a
    /// comment inside `<svg>`, or anything when it starts with such a node.
    pub(crate) fn has_uncollected_css(&self, node: NodeId) -> bool {
        let Some(first) = self[node].first_child else {
            return false;
        };
        let starts_with_text = matches!(
            self[first].data,
            NodeData::Text { .. } | NodeData::Template { .. }
        );
        let mut has_template = false;
        let mut has_text = false;
        let mut next = Some(first);
        while let Some(id) = next {
            match &self[id].data {
                NodeData::Template { .. } => has_template = true,
                NodeData::Text { text } if id != first || !starts_with_text => {
                    has_text |= !text.as_str(self.text_input()).trim().is_empty();
                }
                _ => {}
            }
            next = self[id].next_sibling;
        }
        // Text joined with template code is collected whole.
        if starts_with_text {
            has_text && !has_template
        } else {
            has_text || has_template
        }
    }

    /// Whether this `style` node has `data-css-inline="keep"`.
    pub(crate) fn is_marked_keep(&self, node: NodeId) -> bool {
        self.element_data(node)
            .is_some_and(|element| element.attributes.get_css_inline() == Some("keep"))
    }

    fn style_contents(&self) -> impl Iterator<Item = (NodeId, StyleContent<'_>)> + '_ {
        self.styles.iter().filter_map(|node_id| {
            let first = self[*node_id].first_child?;
            let first_text = match &self[first].data {
                NodeData::Text { text } => Some(text),
                NodeData::Template { .. } => None,
                _ => return None,
            };
            // Template code inside `<svg>` splits the CSS into several nodes
            let mut has_template = first_text.is_none();
            let mut next = self[first].next_sibling;
            while let Some(id) = next {
                has_template |= matches!(self[id].data, NodeData::Template { .. });
                next = self[id].next_sibling;
            }
            if let (Some(text), false) = (first_text, has_template) {
                return Some((*node_id, StyleContent::Text(text)));
            }
            let mut css = String::new();
            let mut next = Some(first);
            while let Some(id) = next {
                match &self[id].data {
                    NodeData::Text { text } => css.push_str(text.as_str(self.text_input())),
                    NodeData::Template { text } => css.push_str(text),
                    _ => {}
                }
                next = self[id].next_sibling;
            }
            Some((*node_id, StyleContent::Joined(css)))
        })
    }

    /// Iterate over `href` attribute values of `link[rel~=stylesheet]` tags.
    pub(crate) fn stylesheets(&self) -> impl Iterator<Item = &str> + '_ {
        self.linked_stylesheets.iter().filter_map(|node_id| {
            self.element_data(*node_id)
                .and_then(|data| data.attributes.get(local_name!("href")))
        })
    }

    /// Stop collecting `style` and `link` tags whose `media` attribute does not apply,
    /// keeping them in the output as written if requested.
    pub(crate) fn skip_other_media(
        &mut self,
        applies: impl Fn(&str) -> bool,
        keep_styles: bool,
        keep_links: bool,
    ) {
        let nodes = &self.nodes;
        let element_data = &self.element_data;
        let kept = &mut self.kept_stylesheets;
        let mut filter = |ids: &mut Vec<NodeId>, keep: bool| {
            ids.retain(|node_id| {
                let media = match nodes[node_id.get()].data {
                    NodeData::Element { element, .. } => Some(&element_data[element as usize]),
                    _ => None,
                }
                .and_then(|element| element.attributes.get(local_name!("media")));
                if media.is_none_or(&applies) {
                    return true;
                }
                if keep {
                    kept.push(*node_id);
                }
                false
            });
        };
        filter(&mut self.styles, keep_styles);
        filter(&mut self.linked_stylesheets, keep_links);
    }

    /// Keep this `style` node in the output whatever the `style_tags` option says.
    pub(crate) fn keep_stylesheet(&mut self, node: NodeId) {
        self.kept_stylesheets.push(node);
    }

    /// Whether this `style` or `link` node is kept as written.
    pub(crate) fn is_kept_stylesheet(&self, node: NodeId) -> bool {
        self.kept_stylesheets.contains(&node)
    }

    /// Add a new linked stylesheet location.
    pub(super) fn add_linked_stylesheet(&mut self, node: NodeId) {
        self.linked_stylesheets.push(node);
    }

    /// Add a new node to the nodes vector, returning its index.
    pub(super) fn push_node(&mut self, node: NodeData) -> NodeId {
        let next_index = self.nodes.len();
        self.nodes.push(Node::new(node));
        NodeId::new(next_index)
    }

    #[inline]
    pub(super) fn push_element_id(&mut self, node: NodeId) {
        self.elements.push(node);
    }

    /// Whether element indexes are enabled for this document.
    #[inline]
    pub(crate) fn has_indexes(&self) -> bool {
        self.use_indexes
    }

    /// Index an element by its tag name.
    #[inline]
    pub(super) fn index_by_tag(&mut self, node_id: NodeId) {
        if self.use_indexes {
            if let Some(element) = self.element_data(node_id) {
                let key = name_key(element.name.local.as_bytes());
                self.by_tag.entry(key).or_default().push(node_id);
            }
        }
    }

    /// Index an element by its ID attribute value.
    #[inline]
    pub(super) fn index_by_id(&mut self, id: &StrTendril, node_id: NodeId) {
        if self.use_indexes && !id.is_empty() {
            self.by_id
                .entry(name_key(id.as_bytes()))
                .or_default()
                .push(node_id);
        }
    }

    /// Index an element by its class names (space-separated).
    pub(super) fn index_by_classes(&mut self, classes: &StrTendril, node_id: NodeId) {
        if self.use_indexes {
            // Same splitting as the class matcher: CSS whitespace only
            for class in classes
                .split(|c: char| c.is_ascii() && is_selector_whitespace(c as u8))
                .filter(|class| !class.is_empty())
            {
                self.by_class
                    .entry(name_key(class.as_bytes()))
                    .or_default()
                    .push(node_id);
            }
        }
    }

    /// Lookup elements by ID attribute value.
    #[inline]
    pub(crate) fn get_by_id(&self, id: &str) -> &[NodeId] {
        self.by_id
            .get(&name_key(id.as_bytes()))
            .map_or(&[], SmallVec::as_slice)
    }

    /// Lookup elements by class name.
    #[inline]
    pub(crate) fn get_by_class(&self, class: &str) -> &[NodeId] {
        self.by_class
            .get(&name_key(class.as_bytes()))
            .map_or(&[], Vec::as_slice)
    }

    /// Lookup elements by tag name.
    #[inline]
    pub(crate) fn get_by_tag(&self, tag: &str) -> &[NodeId] {
        self.by_tag
            .get(&name_key(tag.as_bytes()))
            .map_or(&[], Vec::as_slice)
    }

    /// Lookup elements by attribute name.
    #[inline]
    pub(crate) fn get_by_attribute(&self, name: &LocalName) -> &[NodeId] {
        self.by_attribute
            .get_or_init(|| {
                let mut index: FxHashMap<LocalName, Vec<NodeId>> = FxHashMap::default();
                let elements = self
                    .elements
                    .iter()
                    .filter_map(|&node_id| Some((node_id, self.element_data(node_id)?)));
                for (node_id, element) in elements {
                    for attribute in &element.attributes.attributes {
                        index
                            .entry(attribute.name.local.clone())
                            .or_default()
                            .push(node_id);
                    }
                    // `class` is stored outside of `attributes`
                    if element.attributes.class.is_some() {
                        index.entry(local_name!("class")).or_default().push(node_id);
                    }
                }
                index
            })
            .get(name)
            .map_or(&[], Vec::as_slice)
    }

    /// Names on the ancestor elements of the given element.
    /// `None` until as many candidates as there are elements asked for them.
    #[inline]
    pub(crate) fn ancestor_names(&self, node_id: NodeId) -> Option<NameSet> {
        let names = if let Some(names) = self.ancestor_names.get() {
            names
        } else {
            let demand = self.ancestor_demand.get().saturating_add(1);
            self.ancestor_demand.set(demand);
            // Fewer candidates rarely skip enough full matches to pay for the tree pass
            if demand < self.elements.len() {
                return None;
            }
            self.ancestor_names
                .get_or_init(|| self.collect_ancestor_names())
        };
        Some(self.names_above(names, node_id))
    }

    /// Names of the parent and its ancestor elements, from `collect_ancestor_names`.
    #[inline]
    fn names_above(&self, names: &[NameSet], node_id: NodeId) -> NameSet {
        self[node_id]
            .parent
            .map_or(NameSet::default(), |parent| names[parent.get()])
    }

    /// Names of each parent node and its ancestor elements; a non-element node ends the chain.
    fn collect_ancestor_names(&self) -> Vec<NameSet> {
        // Nodes outside the tree keep every name, so their children are never skipped
        let mut names = vec![NameSet::ALL; self.nodes.len()];
        let root = NodeId::document_id();
        names[root.get()] = NameSet::default();
        // Pre-order walk, so a parent is done before its children
        let mut next = self[root].first_child;
        while let Some(node_id) = next {
            let node = &self[node_id];
            if node.first_child.is_some() {
                names[node_id.get()] = self
                    .element_data(node_id)
                    .map_or(NameSet::default(), |element| {
                        element_names(element, self.names_above(&names, node_id))
                    });
                next = node.first_child;
                continue;
            }
            let mut current = node_id;
            next = loop {
                let node = &self[current];
                if node.next_sibling.is_some() {
                    break node.next_sibling;
                }
                match node.parent {
                    Some(parent) if parent != root => current = parent,
                    _ => break None,
                }
            };
        }
        names
    }

    /// Whether every ID, class, and tag the selector names outside of nested selectors
    /// (`:not()`, `:is()`, ...) exists in the document, and no pseudo-class there needs a
    /// user action or browser state (`:hover`, `:checked`, ...). Otherwise no element can match.
    pub(crate) fn has_required_names(&self, selector: &Selector) -> bool {
        selector
            .iter_raw_match_order()
            .all(|component| match component {
                Component::ID(id) => self.by_id.contains_key(&name_key(id.as_bytes())),
                Component::Class(class) => self.by_class.contains_key(&name_key(class.as_bytes())),
                // HTML elements match `lower_name`, foreign ones (e.g. SVG) match `name`
                Component::LocalName(local_name) => {
                    self.by_tag
                        .contains_key(&name_key(local_name.name.as_bytes()))
                        || (local_name.name != local_name.lower_name
                            && self
                                .by_tag
                                .contains_key(&name_key(local_name.lower_name.as_bytes())))
                }
                Component::NonTSPseudoClass(pseudo) => pseudo.can_match(),
                _ => true,
            })
    }

    /// Whether the selector may match: its leftmost tag and every class and ID outside of
    /// `()` and `[]` exist in the document. Runs before compiling the selector.
    ///
    /// `selector` is a single complex selector, as `parser::split_selector_list` yields. A string
    /// scan, not a CSS parser: it accepts anything it does not understand (escapes, strings,
    /// comments), so a `true` may still match nothing.
    #[inline]
    pub(crate) fn may_match(&self, selector: &str) -> bool {
        // Indexes are built only for large documents
        if !self.use_indexes {
            return true;
        }
        let bytes = selector.trim_ascii_start().as_bytes();
        if bytes.first().is_some_and(u8::is_ascii_alphabetic) {
            if let Some(name) = extract_identifier(bytes) {
                if !self.has_tag(name) {
                    return false;
                }
            }
        }
        let mut depth = 0_u32;
        let mut rest = bytes;
        while let Some((&byte, tail)) = rest.split_first() {
            rest = tail;
            match byte {
                b'\\' | b'"' | b'\'' | b'/' => return true,
                b',' if depth == 0 => return true,
                b'(' | b'[' => depth = depth.saturating_add(1),
                b')' | b']' => depth = depth.saturating_sub(1),
                b'.' | b'#' if depth == 0 => {
                    if let Some(name) = extract_identifier(rest) {
                        let key = name_key(name);
                        let exists = if byte == b'.' {
                            self.by_class.contains_key(&key)
                        } else {
                            self.by_id.contains_key(&key)
                        };
                        if !exists {
                            return false;
                        }
                        rest = &rest[name.len()..];
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// Whether an element with this tag name may exist.
    /// HTML elements match the lowercase name, foreign ones (e.g. SVG) the exact one.
    fn has_tag(&self, name: &[u8]) -> bool {
        if self.by_tag.contains_key(&name_key(name)) {
            return true;
        }
        if !name.iter().any(u8::is_ascii_uppercase) {
            return false;
        }
        let mut buffer = [0u8; 64];
        // Longer names are rare enough to skip the check
        let Some(lower) = buffer.get_mut(..name.len()) else {
            return true;
        };
        lower.copy_from_slice(name);
        lower.make_ascii_lowercase();
        self.by_tag.contains_key(&name_key(lower))
    }

    pub(crate) fn detach_node(&mut self, node: NodeId) {
        self.detach(node);
    }

    /// Detach a node from its siblings and its parent.
    ///
    /// Before:
    ///
    ///   [Parent]
    ///     ↓
    ///    ... [Previous] <--> [Node] <--> [Next] ...
    ///
    /// After:
    ///
    ///   [Parent]
    ///     ↓
    ///    ... [Previous] <--> [Next] ...
    pub(super) fn detach(&mut self, node: NodeId) {
        // Save references to the parent and sibling nodes of the node being detached.
        let (parent, previous_sibling, next_sibling) = {
            let node = &mut self[node];
            (
                node.parent.take(),
                node.previous_sibling.take(),
                node.next_sibling.take(),
            )
        };

        if let Some(next_sibling) = next_sibling {
            // Point next sibling one step back to bypass the detached node
            self[next_sibling].previous_sibling = previous_sibling;
        } else if let Some(parent) = parent {
            // No next sibling - this node was the last child of the parent node, now the previous
            // sibling becomes the last child
            self[parent].last_child = previous_sibling;
        }

        if let Some(previous_sibling) = previous_sibling {
            // Point the previous sibling one step forward to bypass the detached node
            self[previous_sibling].next_sibling = next_sibling;
        } else if let Some(parent) = parent {
            // No previous sibling - this node was the first child of the parent node, now the next
            // sibling becomes the first child
            self[parent].first_child = next_sibling;
        }
    }

    /// Remove all the children from node and append them to `new_parent`.
    pub(super) fn reparent_children(&mut self, node: NodeId, new_parent: NodeId) {
        // Re-read `first_child` each iteration: `append` calls `detach` internally, which clears
        // `child.next_sibling` and updates `node.first_child` to the former second child.
        while let Some(child) = self[node].first_child {
            self.append(new_parent, child);
        }
    }

    /// Append a new child node to a parent node.
    ///
    /// If the parent node already has children. Before:
    ///
    ///   [Parent]
    ///      ↓
    ///   [Child1] <--> [Child2] <--> ...
    ///
    /// After:
    ///
    ///   [Parent]
    ///      ↓
    ///   [Child1] <--> [Child2] <--> [New] ...
    ///
    /// If the parent node has no children. Before:
    ///
    ///   [Parent]
    ///
    /// After:
    ///
    ///   [Parent]
    ///     ↓
    ///   [New]
    ///
    /// So, [New} becomes the first child of [Parent].
    pub(super) fn append(&mut self, parent: NodeId, node: NodeId) {
        // Detach `node` from its current parent (if any)
        self.detach(node);

        // Set `node` parent to the specified parent
        self[node].parent = Some(parent);

        if let Some(last_child) = self[parent].last_child.take() {
            // Connect `node` with the last child (if any) by adding `node` after it
            self[node].previous_sibling = Some(last_child);
            self[last_child].next_sibling = Some(node);
        } else {
            // No last child - it becomes the first child
            self[parent].first_child = Some(node);
        }

        // Now, `node` is the last child of the new parent
        self[parent].last_child = Some(node);
    }

    /// Insert a new node right before a given sibling node.
    ///
    /// In general, this method transforms this relationship:
    ///
    ///   ... <--> [Previous] <--> [Sibling] <--> [Next] --> ...
    ///
    /// into this:
    ///
    ///   ... <--> [Previous] <--> [New] <--> [Sibling] <--> [Next] <--> ...
    ///
    /// If [Sibling] node is the first child (i.e., no [Previous] exists), the method also updates the parent node:
    ///
    /// Before:
    ///
    ///   [Parent]
    ///     ↓
    ///   [Sibling] <--> [Next] <--> ...
    ///
    /// After:
    ///
    ///   [Parent]
    ///     ↓
    ///   [New] <--> [Sibling] <--> [Next] <--> ...
    ///
    /// So, [New] becomes the first child of [Parent].
    pub(super) fn insert_before(&mut self, sibling: NodeId, node: NodeId) {
        // Detach `node` from its current parent (if any)
        self.detach(node);

        // Set `node` parent to `sibling` parent
        self[node].parent = self[sibling].parent;

        // As it is inserted before, then `next_sibling` should point to `sibling`
        self[node].next_sibling = Some(sibling);

        if let Some(previous_sibling) = self[sibling].previous_sibling.take() {
            // Connect `node` with the previous sibling (if any)
            self[node].previous_sibling = Some(previous_sibling);
            self[previous_sibling].next_sibling = Some(node);
        } else if let Some(parent) = self[sibling].parent {
            // No previous sibling - then it is the first child of its parent, so the parent node
            // should be updated too
            self[parent].first_child = Some(node);
        }

        // Now `node` is the previous sibling of the `sibling` node
        self[sibling].previous_sibling = Some(node);
    }

    /// Returns an iterator over the direct children of a node.
    pub(super) fn children(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        successors(self[node].first_child, |&node| self[node].next_sibling)
    }

    /// Whether a `style` attribute contains `var(`, after character references are decoded.
    pub(crate) fn has_var_in_style_attributes(&self) -> bool {
        self.elements.iter().any(|&id| {
            self.element_data(id)
                .and_then(|element| element.attributes.get(local_name!("style")))
                .is_some_and(|style| contains_var(style.as_bytes()))
        })
    }

    /// Serialize the document to HTML.
    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    pub(crate) fn serialize<'a, W: Write>(
        &self,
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
        serialize_to(
            self,
            writer,
            styles,
            keep_style_tags,
            keep_link_tags,
            minify_css,
            head_style,
            mode,
            attributes,
            keep_classes,
            keep_ids,
            keep_important,
            rewrite_urls_against,
            variables,
        )
    }

    /// Filter this node iterator to elements matching the given selectors.
    pub(crate) fn select<'a, 'c>(
        &'a self,
        selectors: &str,
        caches: &'c mut SelectorCaches,
    ) -> Result<Select<'a, 'c>, ParseError> {
        select(self, selectors, caches)
    }
}

/// The CSS of a `style` tag.
enum StyleContent<'a> {
    /// The text node holding all of it.
    Text(&'a Text),
    /// Text and template code from several nodes.
    Joined(String),
}

impl std::ops::Index<NodeId> for Document<'_> {
    type Output = Node;

    #[inline]
    fn index(&self, id: NodeId) -> &Node {
        &self.nodes[id.get()]
    }
}

impl std::ops::IndexMut<NodeId> for Document<'_> {
    #[inline]
    fn index_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.get()]
    }
}

/// A 256-bit set of hashed tag, ID, and class names.
/// A collision only adds candidates, which full selector matching filters out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NameSet([u64; 4]);

impl NameSet {
    /// Contains every name, so it never excludes an element.
    const ALL: NameSet = NameSet([u64::MAX; 4]);

    /// Each name kind takes its bit from a different byte of the hash.
    #[inline]
    fn insert(&mut self, shift: u32, name: &[u8]) {
        let bit = (name_key(name) >> shift) & 255;
        self.0[(bit >> 6) as usize] |= 1 << (bit & 63);
    }

    #[inline]
    pub(crate) fn insert_tag(&mut self, name: &[u8]) {
        self.insert(40, name);
    }

    #[inline]
    pub(crate) fn insert_id(&mut self, name: &[u8]) {
        self.insert(48, name);
    }

    #[inline]
    pub(crate) fn insert_class(&mut self, name: &[u8]) {
        self.insert(56, name);
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.0.iter().all(|&word| word == 0)
    }

    #[inline]
    pub(crate) fn contains_all(&self, other: &NameSet) -> bool {
        self.0
            .iter()
            .zip(other.0)
            .all(|(&own, required)| required & !own == 0)
    }
}

/// `names` extended with the tag, ID, and class names of an element.
fn element_names(element: &ElementData, mut names: NameSet) -> NameSet {
    let tag = element.name.local.as_bytes();
    if tag.iter().any(u8::is_ascii_uppercase) {
        names.insert_tag(&tag.to_ascii_lowercase());
    } else {
        names.insert_tag(tag);
    }
    // Any namespace, as an extra name only adds candidates
    for id in element
        .attributes
        .attributes
        .iter()
        .filter(|attribute| attribute.name.local == local_name!("id"))
    {
        names.insert_id(id.value.as_bytes());
    }
    if let Some(class) = &element.attributes.class {
        // Same splitting as the class matcher: CSS whitespace only
        for name in class
            .value
            .as_bytes()
            .split(|&b| is_selector_whitespace(b))
            .filter(|name| !name.is_empty())
        {
            names.insert_class(name);
        }
    }
    names
}

/// Index key of an ID, class, or tag name.
/// A collision only adds candidates, which full selector matching filters out.
#[inline]
fn name_key(name: &[u8]) -> u64 {
    hash_class_name(name)
}

/// Extract a CSS identifier (class/id/tag name) from a byte slice.
/// Returns the identifier as a byte slice if valid, `None` otherwise.
#[inline]
fn extract_identifier(bytes: &[u8]) -> Option<&[u8]> {
    // Find the end of the identifier (ASCII letters, digits, underscore, hyphen)
    let end = bytes
        .iter()
        .position(|&b| !matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-'))
        .unwrap_or(bytes.len());

    // An escape or non-ASCII char continues the name, so the prefix is not the full name
    if end == 0 || bytes.get(end).is_some_and(|&b| b == b'\\' || !b.is_ascii()) {
        return None;
    }

    Some(&bytes[..end])
}

#[cfg(test)]
mod tests {
    use super::{
        super::{node::ElementData, selectors::Selectors},
        *,
    };
    use html5ever::{local_name, ns, QualName};
    use test_case::test_case;

    fn new_element(doc: &mut Document<'_>) -> NodeData {
        NodeData::Element {
            element: doc.push_element_data(ElementData::new(
                QualName::new(None, ns!(), local_name!("span")),
                vec![],
            )),
            inlining_ignored: false,
        }
    }

    fn roundtrip(input: &str) -> Vec<u8> {
        let mut buffer = Vec::new();
        let doc = Document::parse_with_options(input, 0, InliningMode::Document);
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
        .expect("Failed to serialize");
        buffer
    }

    #[test_case(".exists", true; "class")]
    #[test_case("h1.exists#title", true; "compound")]
    #[test_case("body > h1.exists", true; "child")]
    #[test_case("h1.missing", false; "missing_class_in_compound")]
    #[test_case("h1#missing", false; "missing_id_in_compound")]
    #[test_case("body .missing h1", false; "missing_class_in_ancestor")]
    #[test_case("article ~ h1", false; "missing_tag_in_sibling")]
    #[test_case("h1:not(.missing)", true; "missing_class_in_negation")]
    #[test_case(".exists:not(#missing)", true; "missing_id_in_negation")]
    #[test_case("BODY H1", true; "uppercase_tags")]
    #[test_case("svg foreignObject", true; "mixed_case_foreign_tag")]
    #[test_case("h1:hover", false; "hover")]
    #[test_case("h1:focus", false; "focus")]
    #[test_case("h1:active", false; "active")]
    #[test_case("h1:visited", false; "visited")]
    #[test_case("h1:enabled", false; "enabled")]
    #[test_case("h1:disabled", false; "disabled")]
    #[test_case("h1:checked", false; "checked")]
    #[test_case("h1:indeterminate", false; "indeterminate")]
    #[test_case(".exists:hover h1", false; "hover_in_ancestor")]
    #[test_case(":not(.missing):hover", false; "hover_after_negation")]
    #[test_case("h1:not(:hover)", true; "hover_in_negation")]
    #[test_case("h1:link", true; "link")]
    #[test_case("h1:any-link", true; "any_link")]
    fn test_has_required_names(selector: &str, expected: bool) {
        let html = format!(
            r#"<html><body><h1 class="exists" id="title">Test</h1><svg><foreignObject></foreignObject></svg><!-- {} --></body></html>"#,
            "x".repeat(1024)
        );
        let doc = Document::parse_with_options(&html, 0, InliningMode::Document);
        let selectors = Selectors::compile(selector).expect("Invalid selector");
        assert_eq!(doc.has_required_names(&selectors.0[0]), expected);
    }

    #[test_case(".x", true; "subject only")]
    #[test_case(".a .x", true; "class")]
    #[test_case(".b.a .x", true; "classes")]
    #[test_case(".missing .x", false; "missing class")]
    #[test_case(".a.missing .x", false; "missing class in compound")]
    #[test_case("#i .x", true; "id")]
    #[test_case("#missing > .x", false; "missing id")]
    #[test_case("div section .x", true; "tags")]
    #[test_case("article .x", false; "missing tag")]
    #[test_case("DIV .x", true; "uppercase tag")]
    #[test_case("ARTICLE .x", false; "missing uppercase tag")]
    #[test_case("foreignObject .x", true; "mixed case foreign tag")]
    #[test_case("foreignobject .x", true; "lowercase foreign tag")]
    #[test_case(".n .x", false; "non css whitespace in class")]
    #[test_case(".m\\a0 n .x", true; "escaped non css whitespace in class")]
    #[test_case(".c .x", true; "form feed in class")]
    #[test_case(":not(.missing) .x", true; "negation")]
    #[test_case(".missing + svg .x", true; "adjacent sibling")]
    #[test_case(".missing ~ svg > foreignObject > .x", true; "general sibling")]
    #[test_case("article .missing + svg .x", false; "ancestor of sibling")]
    fn test_ancestor_names(selector: &str, may_match: bool) {
        let html = "<div class=\"a b\" id=\"i\"><section class=\"m\u{A0}n c\x0Cd\"><span></span><svg><foreignObject><p class=\"x\">T</p></foreignObject></svg></section></div>";
        let doc = Document::parse_with_options(html, 0, InliningMode::Document);
        let subject = *doc
            .elements
            .iter()
            .find(|&&id| {
                doc.element_data(id).is_some_and(|e| {
                    e.attributes
                        .class
                        .as_ref()
                        .is_some_and(|c| &*c.value == "x")
                })
            })
            .expect("Missing subject");
        let selectors = Selectors::compile(selector).expect("Invalid selector");
        let required = super::super::selectors::ancestor_names(&selectors.0[0]);
        assert_eq!(
            doc.names_above(&doc.collect_ancestor_names(), subject)
                .contains_all(&required),
            may_match
        );
    }

    #[test_case(".a", true; "class")]
    #[test_case("p.a#x", true; "compound")]
    #[test_case("P.a", true; "uppercase_tag")]
    #[test_case(".a .missing", false; "missing_descendant_class")]
    #[test_case("#x .missing", false; "missing_class_after_id")]
    #[test_case(".a #missing", false; "missing_id_after_class")]
    #[test_case(".missing > p", false; "missing_anchor_class")]
    #[test_case("p.a.missing", false; "missing_class_in_compound")]
    #[test_case("p#missing", false; "missing_id_in_compound")]
    #[test_case("h1 .a", false; "missing_anchor_tag")]
    #[test_case(".a:not(.missing)", true; "class_in_negation")]
    #[test_case(".a:is(.missing, .a)", true; "class_in_is")]
    #[test_case(".a:nth-child(2n of .missing)", true; "class_in_nth_child")]
    #[test_case(".a [class~=missing]", true; "class_in_attribute")]
    #[test_case(".a [title='.missing']", true; "class_in_quotes")]
    #[test_case(".a .mis\\73 sing", true; "escape")]
    #[test_case(".a, .missing", true; "list")]
    #[test_case(".a /* .missing */", true; "comment")]
    #[test_case(".a .missing\u{e9}", true; "non_ascii")]
    fn test_may_match(selector: &str, expected: bool) {
        let html = format!(
            r#"<html><body><p class="a" id="x">A</p><!-- {} --></body></html>"#,
            "x".repeat(1024)
        );
        let doc = Document::parse_with_options(&html, 0, InliningMode::Document);
        assert_eq!(doc.may_match(selector), expected);
    }

    #[test]
    fn test_may_match_without_indexes() {
        let doc = Document::parse_with_options("<p>A</p>", 0, InliningMode::Document);
        assert!(doc.may_match(".a .missing"));
    }

    #[test]
    fn test_collect_styles() {
        let doc = Document::parse_with_options(
            r"
<head>
  <style>h1 { color:blue; }</style>
  <style>h1 { color:red }</style>
  <style data-css-inline='ignore'>h1 { color:yellow; }</style>
</head>",
            0,
            InliningMode::Document,
        );
        let styles = doc.styles().map(|(_, content)| content).collect::<Vec<_>>();
        assert_eq!(styles.len(), 2);
        assert_eq!(styles[0], "h1 { color:blue; }");
        assert_eq!(styles[1], "h1 { color:red }");
    }

    #[test]
    fn test_collect_stylesheets() {
        let doc = Document::parse_with_options(
            r"
<head>
  <link href='styles1.css' rel='stylesheet' type='text/css'>
  <link href='styles2.css' rel='stylesheet' type='text/css'>
  <link href='' rel='stylesheet' type='text/css'>
  <link href='styles3.css' rel='stylesheet' type='text/css' data-css-inline='ignore'>
</head>",
            0,
            InliningMode::Document,
        );
        let links = doc.stylesheets().collect::<Vec<_>>();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0], "styles1.css");
        assert_eq!(links[1], "styles2.css");
    }

    #[test]
    fn test_insert_before() {
        let mut doc = Document::with_capacity("", 0);

        let node1_id = {
            let element = new_element(&mut doc);
            doc.push_node(element)
        };
        let node2_id = {
            let element = new_element(&mut doc);
            doc.push_node(element)
        };
        let new_node_id = {
            let element = new_element(&mut doc);
            doc.push_node(element)
        };

        let document_id = NodeId::document_id();
        doc.append(document_id, node1_id);
        doc.append(document_id, node2_id);

        doc.insert_before(node2_id, new_node_id);

        assert_eq!(doc[node2_id].previous_sibling, Some(new_node_id));
        assert_eq!(doc[new_node_id].next_sibling, Some(node2_id));
    }

    #[test]
    fn test_append() {
        let mut doc = Document::with_capacity("", 0);

        let node1_id = {
            let element = new_element(&mut doc);
            doc.push_node(element)
        };
        let node2_id = {
            let element = new_element(&mut doc);
            doc.push_node(element)
        };

        let document_id = NodeId::document_id();
        doc.append(document_id, node1_id);
        doc.append(document_id, node2_id);

        assert_eq!(doc[document_id].last_child, Some(node2_id));
        assert_eq!(doc[node1_id].next_sibling, Some(node2_id));
        assert_eq!(doc[node2_id].previous_sibling, Some(node1_id));
    }

    #[test_case("<!DOCTYPE html><html><head><title>Title of the document</title></head><body></body></html>")]
    #[test_case("<!DOCTYPE html><html><head><title>Title of the document</title></head><body><hr></body></html>")]
    fn test_roundtrip(input: &str) {
        assert_eq!(roundtrip(input), input.as_bytes());
    }

    #[test]
    fn test_ignore_children() {
        assert_eq!(roundtrip("<!DOCTYPE html><html><head><title>Title of the document</title></head><body><hr><hr></hr></hr></body></html>"), b"<!DOCTYPE html><html><head><title>Title of the document</title></head><body><hr><hr></body></html>");
    }

    #[test]
    fn test_pseudo_class() {
        let output = roundtrip("<!DOCTYPE html><html><head><title>Title of the document</title><style>h1:hover { color:blue; }</style></head><body><h1>Hello world!</h1></body></html>");
        assert_eq!(output, b"<!DOCTYPE html><html><head><title>Title of the document</title></head><body><h1>Hello world!</h1></body></html>");
    }

    #[test]
    fn test_comment() {
        let output = roundtrip(
            "<html><head><title>Title of the document</title></head><body><!--TTT--></body></html>",
        );
        assert_eq!(output, b"<html><head><title>Title of the document</title></head><body><!--TTT--></body></html>");
    }

    #[test]
    fn test_debug() {
        let doc =
            Document::parse_with_options("<html><body></body></html>", 0, InliningMode::Document);
        assert_eq!(format!("{doc:?}"), "Document { nodes: [Node { parent: None, next_sibling: None, previous_sibling: None, first_child: None, last_child: None, data: Document }, Node { parent: None, next_sibling: None, previous_sibling: None, first_child: Some(NodeId(2)), last_child: Some(NodeId(2)), data: Document }, Node { parent: Some(NodeId(1)), next_sibling: None, previous_sibling: None, first_child: Some(NodeId(3)), last_child: Some(NodeId(4)), data: Element { element: 0, inlining_ignored: false } }, Node { parent: Some(NodeId(2)), next_sibling: Some(NodeId(4)), previous_sibling: None, first_child: None, last_child: None, data: Element { element: 1, inlining_ignored: false } }, Node { parent: Some(NodeId(2)), next_sibling: None, previous_sibling: Some(NodeId(3)), first_child: None, last_child: None, data: Element { element: 2, inlining_ignored: false } }], element_data: [ElementData { name: QualName { prefix: None, ns: Atom('http://www.w3.org/1999/xhtml' type=static), local: Atom('html' type=inline) }, attributes: Attributes { attributes: [], class: None } }, ElementData { name: QualName { prefix: None, ns: Atom('http://www.w3.org/1999/xhtml' type=static), local: Atom('head' type=inline) }, attributes: Attributes { attributes: [], class: None } }, ElementData { name: QualName { prefix: None, ns: Atom('http://www.w3.org/1999/xhtml' type=static), local: Atom('body' type=inline) }, attributes: Attributes { attributes: [], class: None } }], styles: [], linked_stylesheets: [], .. }");
    }

    #[test]
    fn test_edit_document() {
        let mut doc = Document::parse_with_options(
            "<html><body><a></a><b></b></body></html>",
            0,
            InliningMode::Document,
        );
        let a_id = NodeId::new(5);
        assert_eq!(
            doc.element_data(a_id).expect("Element does not exist").name,
            QualName::new(None, ns!(html), local_name!("a"))
        );
        let b_id = NodeId::new(6);
        assert_eq!(
            doc.element_data(b_id).expect("Element does not exist").name,
            QualName::new(None, ns!(html), local_name!("b"))
        );
        // `a` is the previous sibling of `b`
        // `b` is the next sibling of `a`
        assert_eq!(doc[b_id].previous_sibling, Some(a_id));
        assert_eq!(doc[a_id].next_sibling, Some(b_id));
        // Detach `b`, so it has no previous sibling
        // And `a` has not next sibling
        doc.detach(b_id);
        assert_eq!(doc[b_id].previous_sibling, None);
        assert_eq!(doc[a_id].next_sibling, None);
        let head_id = NodeId::new(3);
        let body_id = NodeId::new(4);
        // Detach `head`, so previous sibling of `body` is empty
        doc.detach(head_id);
        assert_eq!(doc[body_id].next_sibling, None);
    }
}
