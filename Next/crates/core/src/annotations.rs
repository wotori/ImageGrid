//! Private, per-selection presentation order. An explicit prefix is followed by
//! newly imported items in source order. Sequence positions never change.
use crate::{
    model::{ItemId, RibbonId},
    selection::{Selection, SelectionError},
};
use std::collections::HashSet;

impl Selection {
    pub fn presentation(&self, ribbon: &RibbonId) -> Result<Vec<ItemId>, SelectionError> {
        let members = self.items(ribbon)?;
        let Some(prefix) = self.orders.get(ribbon) else {
            return Ok(members.cloned().collect());
        };
        let placed: HashSet<_> = prefix.iter().collect();
        let mut ids = prefix.clone();
        ids.extend(members.filter(|id| !placed.contains(*id)).cloned());
        Ok(ids)
    }
    pub fn restore_order(
        &mut self,
        ribbon: RibbonId,
        items: Vec<ItemId>,
    ) -> Result<(), SelectionError> {
        self.positions(&ribbon)?;
        let mut seen = HashSet::new();
        for id in &items {
            if self.placement(id)? != &ribbon || !seen.insert(id) {
                return Err(SelectionError::InvalidOrder);
            }
        }
        self.orders.insert(ribbon, items);
        Ok(())
    }
}
