//! A selection owns its decisions. Only immutable source order is shared.

use crate::model::{ItemId, RibbonId, SelectionId, Sequence};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub enum SelectionError {
    DuplicateRibbon(RibbonId),
    MissingRibbon(RibbonId),
    MissingItem(ItemId),
    DuplicateSelection(SelectionId),
    EmptyName,
    InvalidOrder,
}

#[derive(Clone, Debug)]
pub struct Ribbon {
    pub id: RibbonId,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Annotation {
    pub reference: String,
    pub tags: BTreeSet<String>,
    pub bookmarked: bool,
    pub comment: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

/// The UI supplies ribbon IDs and display names in bottom-to-top order.
/// Position sets are ordered by the source, independent of move history.
#[derive(Debug)]
pub struct Selection {
    id: SelectionId,
    sequence: Arc<Sequence>,
    ribbons: Vec<Ribbon>,
    base: usize,
    placement: Vec<usize>,
    members: Vec<BTreeSet<usize>>,
    focus: Option<usize>,
    annotations: HashMap<usize, Annotation>,
    pub(crate) orders: HashMap<RibbonId, Vec<ItemId>>,
}

impl Selection {
    pub fn new(
        id: SelectionId,
        sequence: Arc<Sequence>,
        ribbons: Vec<Ribbon>,
        base_id: &RibbonId,
    ) -> Result<Self, SelectionError> {
        let mut ids = std::collections::HashSet::new();
        for ribbon in &ribbons {
            if ribbon.name.trim().is_empty() {
                return Err(SelectionError::EmptyName);
            }
            if !ids.insert(&ribbon.id) {
                return Err(SelectionError::DuplicateRibbon(ribbon.id.clone()));
            }
        }
        let base = ribbons
            .iter()
            .position(|r| r.id == *base_id)
            .ok_or_else(|| SelectionError::MissingRibbon(base_id.clone()))?;
        let count = sequence.order().len();
        let mut members = vec![BTreeSet::new(); ribbons.len()];
        members[base] = (0..count).collect();
        Ok(Self {
            id,
            sequence,
            ribbons,
            base,
            placement: vec![base; count],
            members,
            focus: (count > 0).then_some(0),
            annotations: HashMap::new(),
            orders: HashMap::new(),
        })
    }

    pub fn copy_as(&self, id: SelectionId) -> Result<Self, SelectionError> {
        if id == self.id {
            return Err(SelectionError::DuplicateSelection(id));
        }
        Ok(Self {
            id,
            sequence: Arc::clone(&self.sequence),
            ribbons: self.ribbons.clone(),
            base: self.base,
            placement: self.placement.clone(),
            members: self.members.clone(),
            focus: self.focus,
            annotations: self.annotations.clone(),
            orders: self.orders.clone(),
        })
    }

    pub fn id(&self) -> &SelectionId {
        &self.id
    }

    pub fn sequence(&self) -> &Sequence {
        &self.sequence
    }

    pub fn ribbons(&self) -> &[Ribbon] {
        &self.ribbons
    }

    pub fn base(&self) -> &RibbonId {
        &self.ribbons[self.base].id
    }

    pub(crate) fn set_base(&mut self, ribbon: &RibbonId) -> Result<(), SelectionError> {
        self.base = self.ribbon_index(ribbon)?;
        Ok(())
    }

    fn item_index(&self, id: &ItemId) -> Result<usize, SelectionError> {
        self.sequence
            .position(id)
            .ok_or_else(|| SelectionError::MissingItem(id.clone()))
    }

    fn ribbon_index(&self, id: &RibbonId) -> Result<usize, SelectionError> {
        self.ribbons
            .iter()
            .position(|r| r.id == *id)
            .ok_or_else(|| SelectionError::MissingRibbon(id.clone()))
    }

    pub fn focus(&self) -> Option<&ItemId> {
        self.focus.map(|i| &self.sequence.order()[i])
    }

    pub fn focus_on(&mut self, id: &ItemId) -> Result<(), SelectionError> {
        self.focus = Some(self.item_index(id)?);
        Ok(())
    }

    pub fn placement(&self, id: &ItemId) -> Result<&RibbonId, SelectionError> {
        let position = self.item_index(id)?;
        Ok(&self.ribbons[self.placement[position]].id)
    }

    pub(crate) fn positions(&self, ribbon: &RibbonId) -> Result<&BTreeSet<usize>, SelectionError> {
        Ok(&self.members[self.ribbon_index(ribbon)?])
    }

    pub fn items(
        &self,
        ribbon: &RibbonId,
    ) -> Result<impl ExactSizeIterator<Item = &ItemId> + use<'_>, SelectionError> {
        Ok(self
            .positions(ribbon)?
            .iter()
            .map(|&i| &self.sequence.order()[i]))
    }

    /// Return false when the item is already on the destination ribbon.
    pub fn move_to(&mut self, item: &ItemId, target: &RibbonId) -> Result<bool, SelectionError> {
        let position = self.item_index(item)?;
        let destination = self.ribbon_index(target)?;
        let previous = self.placement[position];
        if previous == destination {
            return Ok(false);
        }
        if let Some(prefix) = self.orders.get_mut(&self.ribbons[previous].id) {
            prefix.retain(|id| id != item);
        }
        if self.orders.contains_key(target) {
            let mut ids = self.presentation(target)?;
            ids.push(item.clone());
            self.orders.insert(target.clone(), ids);
        }
        Ok(self.place(position, destination))
    }

    // Command batches carry explicit order deltas, including their inverse.
    pub(crate) fn apply_placement(
        &mut self,
        item: &ItemId,
        target: &RibbonId,
    ) -> Result<(), SelectionError> {
        self.place(self.item_index(item)?, self.ribbon_index(target)?);
        Ok(())
    }

    /// At a boundary, a step leaves both placement and focus unchanged.
    pub fn step(&mut self, item: &ItemId, direction: Direction) -> Result<bool, SelectionError> {
        let position = self.item_index(item)?;
        let current = self.placement[position];
        let destination = match direction {
            Direction::Up if current + 1 < self.ribbons.len() => current + 1,
            Direction::Down if current > 0 => current - 1,
            _ => return Ok(false),
        };
        self.move_to(item, &self.ribbons[destination].id.clone())
    }

    fn place(&mut self, position: usize, destination: usize) -> bool {
        let previous = self.placement[position];
        if previous == destination {
            return false;
        }
        self.members[previous].remove(&position);
        self.members[destination].insert(position);
        self.placement[position] = destination;
        true
    }

    pub fn annotation(&self, item: &ItemId) -> Result<Option<&Annotation>, SelectionError> {
        Ok(self.annotations.get(&self.item_index(item)?))
    }

    pub fn set_annotation(
        &mut self,
        item: &ItemId,
        value: Annotation,
    ) -> Result<(), SelectionError> {
        let position = self.item_index(item)?;
        if value == Annotation::default() {
            self.annotations.remove(&position);
        } else {
            self.annotations.insert(position, value);
        }
        Ok(())
    }
}
