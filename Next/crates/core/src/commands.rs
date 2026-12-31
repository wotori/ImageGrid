//! Project-wide command receipts and independent, in-memory selection histories.
//! Only reversible data edits enter the stacks. Navigation has its own entry point.

use crate::model::{CommandId, ItemId, ProjectId, RibbonId, SelectionId};
use crate::selection::{Annotation, Selection, SelectionError};
use std::collections::{HashMap, HashSet};

pub const MAX_REVISION: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Operation {
    Move {
        items: Vec<ItemId>,
        target: RibbonId,
    },
    Order {
        ribbon: RibbonId,
        items: Vec<ItemId>,
    },
    Reposition {
        item: ItemId,
        index: usize,
    },
    Annotate {
        item: ItemId,
        value: Annotation,
    },
    SetBase(RibbonId),
    Undo,
    Redo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Command {
    pub project: ProjectId,
    pub selection: SelectionId,
    pub id: CommandId,
    pub expected_revision: u64,
    pub operation: Operation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Receipt {
    pub project: ProjectId,
    pub selection: SelectionId,
    pub id: CommandId,
    pub revision: u64,
    pub affected: Vec<ItemId>,
    pub focus: Option<ItemId>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CommandError {
    WrongContext,
    DuplicateSelection(SelectionId),
    DuplicateItem(ItemId),
    InvalidSelection(SelectionError),
    CommandIdConflict,
    RevisionConflict { current: u64 },
    RevisionExhausted,
    InvalidHistory,
}

impl From<SelectionError> for CommandError {
    fn from(value: SelectionError) -> Self {
        Self::InvalidSelection(value)
    }
}

/// A sparse delta contains everything needed to reverse the edit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Change {
    Placement {
        item: ItemId,
        before: RibbonId,
        after: RibbonId,
    },
    Order {
        ribbon: RibbonId,
        before: Option<Vec<ItemId>>,
        after: Option<Vec<ItemId>>,
    },
    Note {
        item: ItemId,
        before: Annotation,
        after: Annotation,
    },
    Base {
        before: RibbonId,
        after: RibbonId,
    },
}

impl Change {
    fn reversed(&self) -> Self {
        match self {
            Self::Placement {
                item,
                before,
                after,
            } => Self::Placement {
                item: item.clone(),
                before: after.clone(),
                after: before.clone(),
            },
            Self::Order {
                ribbon,
                before,
                after,
            } => Self::Order {
                ribbon: ribbon.clone(),
                before: after.clone(),
                after: before.clone(),
            },
            Self::Note {
                item,
                before,
                after,
            } => Self::Note {
                item: item.clone(),
                before: after.clone(),
                after: before.clone(),
            },
            Self::Base { before, after } => Self::Base {
                before: after.clone(),
                after: before.clone(),
            },
        }
    }

    // Only constructed from validated IDs. Session never exposes mutable selections.
    fn apply(&self, selection: &mut Selection) {
        match self {
            Self::Placement { item, after, .. } => {
                selection
                    .apply_placement(item, after)
                    .expect("validated placement");
            }
            Self::Order { ribbon, after, .. } => {
                if let Some(items) = after {
                    selection.orders.insert(ribbon.clone(), items.clone());
                } else {
                    selection.orders.remove(ribbon);
                }
            }
            Self::Note { item, after, .. } => {
                selection
                    .set_annotation(item, after.clone())
                    .expect("validated member");
            }
            Self::Base { after, .. } => selection.set_base(after).expect("validated base"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub receipt: Receipt,
    /// Empty for a replay or a no-op. Consumers must never publish an event for either.
    pub changes: Vec<Change>,
    pub replayed: bool,
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Edit {
    changes: Vec<Change>,
    focus: Option<ItemId>,
}

struct Track {
    selection: Selection,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

impl Track {
    /// Resolve every ID before changing any placement or history stack.
    fn prepare(&self, operation: &Operation) -> Result<Edit, CommandError> {
        let s = &self.selection;
        let mut edit = Edit {
            changes: Vec::new(),
            focus: s.focus().cloned(),
        };
        match operation {
            Operation::Move { items, target } => {
                s.positions(target)?;
                let mut seen = HashSet::new();
                for item in items {
                    if !seen.insert(item) {
                        return Err(CommandError::DuplicateItem(item.clone()));
                    }
                    let before = s.placement(item)?;
                    if before != target {
                        edit.changes.push(Change::Placement {
                            item: item.clone(),
                            before: before.clone(),
                            after: target.clone(),
                        });
                    }
                }
                if !edit.changes.is_empty() {
                    for r in s.ribbons() {
                        let Some(prefix) = s.orders.get(&r.id) else {
                            continue;
                        };
                        let mut after = prefix.clone();
                        if &r.id == target {
                            after = s.presentation(target)?;
                            after.extend(edit.changes.iter().filter_map(|c| match c {
                                Change::Placement { item, .. } => Some(item.clone()),
                                _ => None,
                            }));
                        } else {
                            after.retain(|id| !seen.contains(id));
                        }
                        if &after != prefix {
                            edit.changes.push(Change::Order {
                                ribbon: r.id.clone(),
                                before: Some(prefix.clone()),
                                after: Some(after),
                            });
                        }
                    }
                }
            }
            Operation::Reposition { item, index } => {
                let ribbon = s.placement(item)?.clone();
                let mut items = s.presentation(&ribbon)?;
                let from = items
                    .iter()
                    .position(|id| id == item)
                    .ok_or(SelectionError::InvalidOrder)?;
                if *index >= items.len() {
                    return Err(SelectionError::InvalidOrder.into());
                }
                if from != *index {
                    items.remove(from);
                    items.insert(*index, item.clone());
                    return self.prepare(&Operation::Order { ribbon, items });
                }
            }
            Operation::Order { ribbon, items } => {
                let mut ids = HashSet::new();
                if items.is_empty() || s.positions(ribbon)?.len() != items.len() {
                    return Err(SelectionError::InvalidOrder.into());
                }
                for id in items {
                    if !ids.insert(id) || s.placement(id)? != ribbon {
                        return Err(SelectionError::InvalidOrder.into());
                    }
                }
                let before = s.orders.get(ribbon).cloned();
                if before.as_ref() != Some(items) {
                    edit.changes.push(Change::Order {
                        ribbon: ribbon.clone(),
                        before,
                        after: Some(items.clone()),
                    });
                }
            }
            Operation::Annotate { item, value } => {
                let before = s.annotation(item)?.cloned().unwrap_or_default();
                if before != *value {
                    edit.changes.push(Change::Note {
                        item: item.clone(),
                        before,
                        after: value.clone(),
                    });
                }
            }
            Operation::SetBase(target) => {
                s.positions(target)?;
                if s.base() != target {
                    edit.changes.push(Change::Base {
                        before: s.base().clone(),
                        after: target.clone(),
                    });
                }
            }
            Operation::Undo => return Ok(self.undo.last().cloned().unwrap_or(edit)),
            Operation::Redo => return Ok(self.redo.last().cloned().unwrap_or(edit)),
        }
        Ok(edit)
    }

    fn commit(&mut self, op: &Operation, edit: &Edit) {
        let inverse = Edit {
            changes: edit.changes.iter().rev().map(Change::reversed).collect(),
            focus: self.selection.focus().cloned(),
        };
        for change in &edit.changes {
            change.apply(&mut self.selection);
        }
        if let Some(id) = &edit.focus {
            self.selection
                .focus_on(id)
                .expect("focus belongs to selection");
        }
        match op {
            Operation::Undo => {
                self.undo.pop();
                self.redo.push(inverse);
            }
            Operation::Redo => {
                self.redo.pop();
                self.undo.push(inverse);
            }
            _ => {
                self.undo.push(inverse);
                self.redo.clear();
            }
        }
    }
}

pub struct Session {
    project: ProjectId,
    revision: u64,
    tracks: HashMap<SelectionId, Track>,
    receipts: HashMap<CommandId, (Command, Receipt)>,
}

impl Session {
    pub fn new(
        project: ProjectId,
        revision: u64,
        selections: impl IntoIterator<Item = Selection>,
    ) -> Result<Self, CommandError> {
        if revision > MAX_REVISION {
            return Err(CommandError::RevisionExhausted);
        }
        let mut tracks = HashMap::new();
        for selection in selections {
            if selection.sequence().project() != &project {
                return Err(CommandError::WrongContext);
            }
            let id = selection.id().clone();
            let track = Track {
                selection,
                undo: Vec::new(),
                redo: Vec::new(),
            };
            if tracks.insert(id.clone(), track).is_some() {
                return Err(CommandError::DuplicateSelection(id));
            }
        }
        Ok(Self {
            project,
            revision,
            tracks,
            receipts: HashMap::new(),
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn selection(&self, id: &SelectionId) -> Option<&Selection> {
        self.tracks.get(id).map(|t| &t.selection)
    }

    pub fn focus_on(&mut self, selection: &SelectionId, item: &ItemId) -> Result<(), CommandError> {
        self.tracks
            .get_mut(selection)
            .ok_or(CommandError::WrongContext)?
            .selection
            .focus_on(item)?;
        Ok(())
    }

    /// Restore the top of a persisted stack only after checking it against
    /// the current selection. Never apply unchecked IDs from a stored delta.
    pub fn restore_top(
        &mut self,
        id: &SelectionId,
        redo: bool,
        edit: Edit,
    ) -> Result<(), CommandError> {
        let track = self.tracks.get_mut(id).ok_or(CommandError::WrongContext)?;
        let s = &track.selection;
        let stack = if redo {
            &mut track.redo
        } else {
            &mut track.undo
        };
        // The base can be changed before the first import. Such an edit has
        // no saved item. Keep the newly acquired focus when applying it.
        let empty_base_edit = matches!(edit.changes.as_slice(), [Change::Base { .. }]);
        if !stack.is_empty()
            || edit.changes.is_empty()
            || (edit.focus.is_none() && !empty_base_edit)
        {
            return Err(CommandError::InvalidHistory);
        }
        if let Some(item) = &edit.focus {
            s.placement(item)?;
        }
        let mut seen = HashSet::new();
        let moved: HashMap<_, _> = edit
            .changes
            .iter()
            .filter_map(|c| match c {
                Change::Placement { item, after, .. } => Some((item, after)),
                _ => None,
            })
            .collect();
        let mut reordered = HashSet::new();
        for change in &edit.changes {
            let valid = match change {
                Change::Placement {
                    item,
                    before,
                    after,
                } => {
                    s.positions(after)?;
                    seen.insert(Some(item)) && before != after && s.placement(item)? == before
                }
                Change::Note {
                    item,
                    before,
                    after,
                } => {
                    seen.insert(Some(item))
                        && before != after
                        && s.annotation(item)?.cloned().unwrap_or_default() == *before
                }
                Change::Order {
                    ribbon,
                    before,
                    after,
                } => {
                    s.positions(ribbon)?;
                    let mut unique = HashSet::new();
                    for id in after.iter().flatten() {
                        if !unique.insert(id)
                            || moved.get(id).copied().unwrap_or(s.placement(id)?) != ribbon
                        {
                            return Err(CommandError::InvalidHistory);
                        }
                    }
                    reordered.insert(ribbon)
                        && s.orders.get(ribbon) == before.as_ref()
                        && before != after
                }
                Change::Base { before, after } => {
                    s.positions(after)?;
                    seen.insert(None) && before != after && s.base() == before
                }
            };
            if !valid {
                return Err(CommandError::InvalidHistory);
            }
        }
        for (r, ids) in &s.orders {
            if !reordered.contains(r) && ids.iter().any(|id| moved.contains_key(id)) {
                return Err(CommandError::InvalidHistory);
            }
        }
        stack.push(edit);
        Ok(())
    }

    pub fn history_top(&self, id: &SelectionId, redo: bool) -> Option<&Edit> {
        let track = self.tracks.get(id)?;
        if redo {
            track.redo.last()
        } else {
            track.undo.last()
        }
    }

    pub fn execute(&mut self, command: Command) -> Result<Outcome, CommandError> {
        if command.project != self.project {
            return Err(CommandError::WrongContext);
        }
        let track = self
            .tracks
            .get_mut(&command.selection)
            .ok_or(CommandError::WrongContext)?;
        if let Some((original, receipt)) = self.receipts.get(&command.id) {
            if original != &command {
                return Err(CommandError::CommandIdConflict);
            }
            return Ok(Outcome {
                receipt: receipt.clone(),
                changes: Vec::new(),
                replayed: true,
            });
        }
        if command.expected_revision != self.revision {
            return Err(CommandError::RevisionConflict {
                current: self.revision,
            });
        }

        let edit = track.prepare(&command.operation)?;
        if !edit.changes.is_empty() {
            if self.revision == MAX_REVISION {
                return Err(CommandError::RevisionExhausted);
            }
            track.commit(&command.operation, &edit);
            self.revision += 1;
        }
        let receipt = Receipt {
            project: self.project.clone(),
            selection: command.selection.clone(),
            id: command.id.clone(),
            revision: self.revision,
            affected: edit
                .changes
                .iter()
                .filter_map(|change| match change {
                    Change::Placement { item, .. } | Change::Note { item, .. } => {
                        Some(item.clone())
                    }
                    Change::Base { .. } | Change::Order { .. } => None,
                })
                .collect(),
            focus: track.selection.focus().cloned(),
        };
        self.receipts
            .insert(command.id.clone(), (command, receipt.clone()));
        Ok(Outcome {
            receipt,
            changes: edit.changes,
            replayed: false,
        })
    }
}

impl Receipt {
    /// A delayed acknowledgement can only settle this exact pending request.
    /// The caller still owns the open view and must never rewind a newer revision.
    pub fn acknowledges(&self, pending: &Command, current_revision: u64) -> bool {
        self.project == pending.project
            && self.selection == pending.selection
            && self.id == pending.id
            && pending.expected_revision == current_revision
            && (self.revision == current_revision
                || current_revision.checked_add(1) == Some(self.revision))
    }
}
