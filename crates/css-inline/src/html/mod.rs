mod attributes;
mod document;
mod element;
mod iter;
mod node;
mod parser;
mod selectors;
mod serializer;
mod templates;
mod variables;

pub(crate) use self::selectors::Specificity;
pub(crate) use document::Document;
pub(crate) use node::{NodeData, NodeId, Text};
pub(crate) use parser::InliningMode;
pub(crate) use serializer::AttributeConversions;
pub(crate) use templates::TemplateDelimiters;
pub use templates::{ParseTemplateSyntaxError, TemplateSyntax};
pub(crate) use variables::{contains_var, CssVariables};

use crate::parser::{strip_important, Declaration};

/// Cascade precedence of a declaration: layer rank, reversed for `!important`, then selector
/// specificity. When equal, a rule later in source order takes precedence.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Precedence(pub(crate) u32, pub(crate) Specificity);

/// A declaration inlined into an element: its position among the parsed declarations and the
/// precedence of the rule it comes from.
#[derive(Copy, Clone)]
pub(crate) struct StyleEntry {
    pub(crate) declaration: u32,
    /// Length of the property name, to skip most mismatches without reading the declaration.
    pub(crate) name_length: u32,
    pub(crate) precedence: Precedence,
}

/// Styles for a single element.
pub(crate) type ElementStyleMap = Vec<StyleEntry>;

/// Accumulated styles of the elements that rules matched.
#[derive(Default)]
pub(crate) struct DocumentStyleMap<'i> {
    /// The parsed declarations that entries point to.
    declarations: &'i [Declaration<'i>],
    /// For each node, its position in `elements` plus one, or zero when no rule matched it.
    slots: Vec<u32>,
    elements: Vec<ElementStyleMap>,
}

impl<'i> DocumentStyleMap<'i> {
    pub(crate) fn new(declarations: &'i [Declaration<'i>], nodes: usize, elements: usize) -> Self {
        DocumentStyleMap {
            declarations,
            slots: vec![0; nodes],
            elements: Vec::with_capacity(elements),
        }
    }

    pub(crate) fn get_or_insert(&mut self, node: NodeId) -> &mut ElementStyleMap {
        let slot = &mut self.slots[node.get()];
        let index = if let Some(index) = (*slot as usize).checked_sub(1) {
            index
        } else {
            let index = self.elements.len();
            self.elements.push(Vec::new());
            *slot = u32::try_from(self.elements.len()).expect("Too many elements");
            index
        };
        &mut self.elements[index]
    }

    /// The styles of `node` in cascade order, lowest first.
    pub(crate) fn sorted(
        &mut self,
        node: NodeId,
        keep_important: bool,
    ) -> Option<ElementStyles<'_>> {
        let declarations = self.declarations;
        let slot = *self.slots.get(node.get())?;
        let entries = self.elements.get_mut((slot as usize).checked_sub(1)?)?;
        // Declarations of equal precedence stay in source order, as a later shorthand resets
        // the longhands before it. Without `!important` in the output, only the order tells
        // that such declarations win
        entries.sort_unstable_by_key(|entry| {
            let important = !keep_important
                && strip_important(declarations[entry.declaration as usize].1).is_some();
            (important, entry.precedence, entry.declaration)
        });
        Some(ElementStyles {
            entries,
            declarations,
        })
    }
}

/// The inlined styles of one element.
#[derive(Copy, Clone, Default)]
pub(crate) struct ElementStyles<'a> {
    entries: &'a [StyleEntry],
    declarations: &'a [Declaration<'a>],
}

impl<'a> ElementStyles<'a> {
    /// Property names and values, in cascade order.
    pub(crate) fn iter(self) -> impl DoubleEndedIterator<Item = (&'a str, &'a str)> + 'a {
        let declarations = self.declarations;
        self.entries.iter().map(move |entry| {
            let (name, value) = &declarations[entry.declaration as usize];
            (name.as_ref(), *value)
        })
    }

    /// Split off the `!important` declarations, which `sorted` puts last without `keep_important`.
    pub(crate) fn split_important(self) -> (Self, Self) {
        let declarations = self.declarations;
        let (normal, important) = self.entries.split_at(self.entries.partition_point(|entry| {
            strip_important(declarations[entry.declaration as usize].1).is_none()
        }));
        let part = |entries| ElementStyles {
            entries,
            declarations,
        };
        (part(normal), part(important))
    }
}
