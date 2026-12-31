//! Navigation borrows a selection, so filters and context never edit the project.
//! Positions always refer to the immutable source sequence unless documented otherwise.

use crate::model::{ItemId, RibbonId};
use crate::selection::{Selection, SelectionError};
use std::ops::Bound::{Excluded, Unbounded};

pub const MAX_WINDOW: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

/// Offset and focus are zero-based positions in the visible view.
#[derive(Debug, PartialEq, Eq)]
pub struct Window {
    pub revision: u64,
    pub total: usize,
    pub offset: usize,
    pub focus: Option<usize>,
    pub items: Vec<ItemId>,
}

#[derive(Default)]
struct View {
    // None is the unfiltered source order. Never copy it just to open a view.
    visible: Option<Vec<usize>>,
    cursor: Option<usize>,
}

impl View {
    fn index_of(&self, position: usize) -> Option<usize> {
        match &self.visible {
            Some(indices) => indices.binary_search(&position).ok(),
            None => Some(position),
        }
    }

    fn source_position(&self, index: usize) -> usize {
        self.visible
            .as_ref()
            .map_or(index, |indices| indices[index])
    }
}

pub struct Navigator<'a> {
    selection: &'a Selection,
    revision: u64,
    view: View,
    parents: Vec<View>,
}

impl<'a> Navigator<'a> {
    pub fn new(selection: &'a Selection, revision: u64) -> Self {
        let cursor = selection
            .focus()
            .and_then(|id| selection.sequence().position(id));
        Self {
            selection,
            revision,
            view: View {
                visible: None,
                cursor,
            },
            parents: Vec::new(),
        }
    }

    fn order(&self) -> &'a [ItemId] {
        self.selection.sequence().order()
    }

    fn position(&self) -> Option<usize> {
        self.view
            .cursor
            .map(|index| self.view.source_position(index))
    }

    pub fn focus(&self) -> Option<&'a ItemId> {
        self.position().map(|pos| &self.order()[pos])
    }

    pub fn focus_on(&mut self, item: &ItemId) -> bool {
        let Some(index) = self
            .selection
            .sequence()
            .position(item)
            .and_then(|pos| self.view.index_of(pos))
        else {
            return false;
        };
        self.view.cursor = Some(index);
        true
    }

    pub fn source_neighbor(&self, step: Step) -> Option<&'a ItemId> {
        let pos = self.position()?;
        let next = match step {
            Step::Previous => pos.checked_sub(1)?,
            Step::Next => pos + 1,
        };
        self.order().get(next)
    }

    pub fn step_ribbon(&mut self, step: Step) -> bool {
        let Some(pos) = self.position() else {
            return false;
        };
        // The cursor can only refer to an item in this borrowed selection.
        let ribbon = self
            .selection
            .placement(&self.order()[pos])
            .expect("valid focus");
        let positions = self.selection.positions(ribbon).expect("valid ribbon");
        let visible = |&p| self.view.index_of(p);
        let next = match step {
            Step::Previous => positions.range(..pos).rev().find_map(visible),
            Step::Next => positions
                .range((Excluded(pos), Unbounded))
                .find_map(visible),
        };
        if let Some(index) = next {
            self.view.cursor = Some(index);
        }
        next.is_some()
    }

    fn push(&mut self, indices: Vec<usize>) {
        let cursor = self
            .position()
            .and_then(|p| indices.binary_search(&p).ok())
            .or_else(|| (!indices.is_empty()).then_some(0));
        let next = View {
            visible: Some(indices),
            cursor,
        };
        self.parents.push(std::mem::replace(&mut self.view, next));
    }

    pub fn isolate(&mut self, ribbon: &RibbonId) -> Result<(), SelectionError> {
        let indices = self
            .selection
            .positions(ribbon)?
            .iter()
            .copied()
            .filter(|&p| self.view.index_of(p).is_some())
            .collect();
        self.push(indices);
        Ok(())
    }

    pub fn filter_tag(&mut self, tag: &str) {
        let indices = (0..self.len())
            .map(|i| self.view.source_position(i))
            .filter(|&p| {
                self.selection
                    .annotation(&self.order()[p])
                    .expect("valid item")
                    .is_some_and(|note| note.tags.contains(tag))
            })
            .collect();
        self.push(indices);
    }

    /// Show the unfiltered sequence and remember where to return.
    pub fn open_source(&mut self) -> bool {
        let Some(pos) = self.position() else {
            return false;
        };
        let next = View {
            visible: None,
            cursor: Some(pos),
        };
        self.parents.push(std::mem::replace(&mut self.view, next));
        true
    }

    pub fn back(&mut self) -> bool {
        let Some(parent) = self.parents.pop() else {
            return false;
        };
        self.view = parent;
        true
    }

    fn len(&self) -> usize {
        self.view
            .visible
            .as_ref()
            .map_or(self.order().len(), Vec::len)
    }

    pub fn window(&self, requested: usize) -> Window {
        let total = self.len();
        let size = requested.min(MAX_WINDOW).min(total);
        let offset = self
            .view
            .cursor
            .unwrap_or(0)
            .saturating_sub(size / 2)
            .min(total - size);
        let items = (offset..offset + size)
            .map(|i| self.order()[self.view.source_position(i)].clone())
            .collect();
        Window {
            revision: self.revision,
            total,
            offset,
            focus: self.view.cursor,
            items,
        }
    }
}
