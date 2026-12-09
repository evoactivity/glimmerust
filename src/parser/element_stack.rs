use std::collections::HashMap;

use super::builder::Parent;

/// The elements, blocks and templates whose children are being read, the
/// innermost last. When recovering, it keeps the stack positions of the
/// open elements by tag name, so that it finds the element an end tag closes
/// without reading every open element.
#[derive(Debug, Default)]
pub(super) struct ElementStack {
    parents: Vec<Parent>,
    /// Whether to keep `element_positions`, which only recovery reads.
    pub index_names: bool,
    /// The tag name of each parent that is an element, taken when it was
    /// pushed.
    names: Vec<Option<String>>,
    /// The stack positions of the open elements with each tag name, lowest
    /// first.
    element_positions: HashMap<String, Vec<usize>>,
    /// The stack positions of the blocks and templates, lowest first.
    container_positions: Vec<usize>,
}

impl ElementStack {
    pub(super) fn push(&mut self, parent: Parent) {
        let position = self.parents.len();
        let name = match &parent {
            Parent::Element(element) => self.index_names.then(|| element.path.original()),
            Parent::Template(_) | Parent::Block(_) => {
                self.container_positions.push(position);
                None
            }
        };
        if let Some(name) = &name {
            self.element_positions
                .entry(name.clone())
                .or_default()
                .push(position);
        }
        self.names.push(name);
        self.parents.push(parent);
    }

    pub(super) fn pop(&mut self) -> Option<Parent> {
        let parent = self.parents.pop()?;
        if let Some(name) = self.names.pop().flatten() {
            if let Some(positions) = self.element_positions.get_mut(&name) {
                positions.pop();
            }
        }
        if !matches!(parent, Parent::Element(_)) {
            self.container_positions.pop();
        }
        Some(parent)
    }

    pub(super) fn last(&self) -> Option<&Parent> {
        self.parents.last()
    }

    pub(super) fn last_mut(&mut self) -> Option<&mut Parent> {
        self.parents.last_mut()
    }

    /// How many elements are above the innermost open element named `name`,
    /// or `None` when no element of that name is open inside the innermost
    /// block or template. It needs `index_names`.
    pub(super) fn elements_above(&self, name: &str) -> Option<usize> {
        let position = *self.element_positions.get(name)?.last()?;
        if self
            .container_positions
            .last()
            .is_some_and(|&container| container > position)
        {
            return None;
        }
        Some(self.parents.len() - 1 - position)
    }
}
