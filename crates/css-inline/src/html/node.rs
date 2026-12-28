use super::attributes::Attributes;
use html5ever::{tendril::StrTendril, QualName};
use std::num::NonZeroU32;

/// Single node in the DOM.
#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) parent: Option<NodeId>,
    pub(crate) next_sibling: Option<NodeId>,
    pub(crate) previous_sibling: Option<NodeId>,
    pub(crate) first_child: Option<NodeId>,
    pub(crate) last_child: Option<NodeId>,
    /// Data specific to the type of node.
    pub(crate) data: NodeData,
}

impl Node {
    #[inline]
    pub(crate) fn new(data: NodeData) -> Node {
        Node {
            parent: None,
            previous_sibling: None,
            next_sibling: None,
            first_child: None,
            last_child: None,
            data,
        }
    }
    #[inline]
    pub(crate) fn as_element(&self) -> Option<&ElementData> {
        match &self.data {
            NodeData::Element { element: data, .. } => Some(data),
            _ => None,
        }
    }
    #[inline]
    pub(crate) fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        match &mut self.data {
            NodeData::Element { element: data, .. } => Some(data),
            _ => None,
        }
    }
}

/// `NodeId` is a unique identifier for each `Node` in the document.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeId(NonZeroU32);

impl NodeId {
    #[inline]
    pub(super) fn new(value: usize) -> NodeId {
        let value = u32::try_from(value).expect("Too many nodes");
        NodeId(NonZeroU32::new(value).expect("Value is zero"))
    }
    #[inline]
    pub(super) fn document_id() -> NodeId {
        NodeId::new(1)
    }
    #[inline]
    pub(crate) fn get(self) -> usize {
        self.0.get() as usize
    }
}

/// Data associated with a `Node`.
#[derive(Debug)]
pub(crate) enum NodeData {
    Document,
    Doctype {
        /// The name and identifiers, as written between `<!DOCTYPE ` and `>`.
        content: StrTendril,
    },
    Text {
        text: Text,
    },
    Comment {
        text: StrTendril,
    },
    /// Template code from text content, written back as is.
    Template {
        text: StrTendril,
    },
    Element {
        element: Box<ElementData>,
        inlining_ignored: bool,
    },
}

/// Text of a text node.
#[derive(Debug, Clone)]
pub(crate) enum Text {
    /// Bytes `start..start + len` of the input HTML.
    Input { start: u32, len: u32 },
    /// Text that differs from the input, such as rewritten line breaks or the rules a `<style>`
    /// tag keeps after inlining.
    Owned(StrTendril),
}

impl Text {
    /// The text, given the input HTML the document was parsed from.
    #[inline]
    pub(crate) fn as_str<'a>(&'a self, input: &'a str) -> &'a str {
        match self {
            Text::Input { start, len } => {
                let start = *start as usize;
                input
                    .get(start..start.saturating_add(*len as usize))
                    .expect("Text range is outside the input")
            }
            Text::Owned(text) => text,
        }
    }
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            Text::Input { len, .. } => *len == 0,
            Text::Owned(text) => text.is_empty(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct ElementData {
    /// The name (tag) of the element.
    pub(crate) name: QualName,
    /// The attributes associated with the element.
    pub(crate) attributes: Attributes,
}

impl ElementData {
    #[inline]
    pub(crate) fn new(name: QualName, attributes: Vec<html5ever::Attribute>) -> ElementData {
        ElementData {
            name,
            attributes: Attributes::new(attributes),
        }
    }
}
