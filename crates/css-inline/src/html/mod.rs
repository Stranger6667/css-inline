mod attributes;
mod document;
mod element;
mod iter;
mod node;
mod parser;
mod selectors;
mod serializer;
mod variables;

pub(crate) use self::selectors::Specificity;
pub(crate) use document::Document;
pub(crate) use node::{NodeData, NodeId};
pub(crate) use parser::InliningMode;
use smallvec::SmallVec;
pub(crate) use variables::{contains_var, CssVariables};

/// Cascade precedence of a declaration: layer rank, then selector specificity.
/// When equal, a rule later in source order takes precedence.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Precedence(pub(crate) u32, pub(crate) Specificity);

/// Styles for a single element: (property name, precedence, value)
pub(crate) type ElementStyleMap<'i> = SmallVec<[(&'i str, Precedence, &'i str); 4]>;

/// Accumulated styles of the elements that rules matched.
#[derive(Default)]
pub(crate) struct DocumentStyleMap<'i> {
    /// For each node, its position in `elements` plus one, or zero when no rule matched it.
    slots: Vec<u32>,
    elements: Vec<ElementStyleMap<'i>>,
}

impl<'i> DocumentStyleMap<'i> {
    pub(crate) fn new(nodes: usize, elements: usize) -> Self {
        DocumentStyleMap {
            slots: vec![0; nodes],
            elements: Vec::with_capacity(elements),
        }
    }

    pub(crate) fn get_or_insert(&mut self, node: NodeId) -> &mut ElementStyleMap<'i> {
        let slot = &mut self.slots[node.get()];
        let index = if let Some(index) = (*slot as usize).checked_sub(1) {
            index
        } else {
            let index = self.elements.len();
            self.elements.push(SmallVec::new());
            *slot = u32::try_from(self.elements.len()).expect("Too many elements");
            index
        };
        &mut self.elements[index]
    }

    pub(crate) fn get_mut(&mut self, node: NodeId) -> Option<&mut ElementStyleMap<'i>> {
        let slot = *self.slots.get(node.get())?;
        self.elements.get_mut((slot as usize).checked_sub(1)?)
    }
}
