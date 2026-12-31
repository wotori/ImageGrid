//! Identity and immutable source order. File locations belong to storage.

use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    EmptyId,
    DuplicateSource(SourceId),
    DuplicateItem(ItemId),
    MissingSource(SourceId),
    MissingItem(ItemId),
    RepeatedPosition(ItemId),
    InvalidRange { start_ms: i64, end_ms: i64 },
    PastSourceEnd(ItemId),
    InvalidDuration(SourceId),
}

// Each domain key is a distinct type, even if an importer uses the same text.
macro_rules! id {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, PartialEq, Hash)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[cfg_attr(feature = "serde", serde(try_from = "String"))]
        pub struct $name(Arc<str>);

        #[cfg(feature = "serde")]
        impl TryFrom<String> for $name {
            type Error = &'static str;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(&value).map_err(|_| "empty id")
            }
        }

        impl $name {
            pub fn new(value: &str) -> Result<Self, ModelError> {
                if value.is_empty() {
                    return Err(ModelError::EmptyId);
                }
                Ok(Self(Arc::from(value)))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

id!(ProjectId);
id!(SourceId);
id!(ItemId);
id!(SequenceId);
id!(SelectionId);
id!(RibbonId);
id!(CommandId);

/// Match the exact integer range of the v1 client contract.
const MAX_MS: i64 = (1 << 53) - 1;

/// A half-open interval. A source may be referenced by overlapping intervals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    start_ms: i64,
    end_ms: i64,
}

impl Interval {
    pub fn new(start_ms: i64, end_ms: i64) -> Result<Self, ModelError> {
        if start_ms < 0 || start_ms >= end_ms || end_ms > MAX_MS {
            return Err(ModelError::InvalidRange { start_ms, end_ms });
        }
        Ok(Self { start_ms, end_ms })
    }

    pub fn bounds(self) -> (i64, i64) {
        (self.start_ms, self.end_ms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub id: SourceId,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub source: SourceId,
    /// None selects the complete source.
    pub interval: Option<Interval>,
}

/// Validate the entire input before returning an addressable catalog.
#[derive(Debug)]
pub struct Catalog {
    project: ProjectId,
    sources: HashMap<SourceId, Source>,
    items: HashMap<ItemId, Item>,
}

impl Catalog {
    pub fn new(
        project: ProjectId,
        sources: impl IntoIterator<Item = Source>,
        items: impl IntoIterator<Item = Item>,
    ) -> Result<Self, ModelError> {
        let mut source_map = HashMap::new();
        for source in sources {
            if source
                .duration_ms
                .is_some_and(|n| !(0..=MAX_MS).contains(&n))
            {
                return Err(ModelError::InvalidDuration(source.id));
            }
            if let Some(old) = source_map.insert(source.id.clone(), source) {
                return Err(ModelError::DuplicateSource(old.id));
            }
        }
        let mut item_map = HashMap::new();
        for item in items {
            let source = source_map
                .get(&item.source)
                .ok_or_else(|| ModelError::MissingSource(item.source.clone()))?;
            if let (Some(range), Some(end)) = (item.interval, source.duration_ms)
                && range.end_ms > end
            {
                return Err(ModelError::PastSourceEnd(item.id));
            }
            if let Some(old) = item_map.insert(item.id.clone(), item) {
                return Err(ModelError::DuplicateItem(old.id));
            }
        }
        Ok(Self {
            project,
            sources: source_map,
            items: item_map,
        })
    }

    pub fn source(&self, id: &SourceId) -> Option<&Source> {
        self.sources.get(id)
    }

    pub fn item(&self, id: &ItemId) -> Option<&Item> {
        self.items.get(id)
    }

    pub fn sequence(&self, id: SequenceId, order: Vec<ItemId>) -> Result<Sequence, ModelError> {
        let mut positions = HashMap::with_capacity(order.len());
        for (index, item) in order.iter().enumerate() {
            if !self.items.contains_key(item) {
                return Err(ModelError::MissingItem(item.clone()));
            }
            if positions.insert(item.clone(), index).is_some() {
                return Err(ModelError::RepeatedPosition(item.clone()));
            }
        }
        Ok(Sequence {
            project: self.project.clone(),
            id,
            order,
            positions,
        })
    }
}

/// A sequence may contain a subset of the project's items, each at most once.
#[derive(Debug)]
pub struct Sequence {
    project: ProjectId,
    id: SequenceId,
    order: Vec<ItemId>,
    positions: HashMap<ItemId, usize>,
}

impl Sequence {
    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    pub fn id(&self) -> &SequenceId {
        &self.id
    }

    pub fn order(&self) -> &[ItemId] {
        &self.order
    }

    pub fn position(&self, item: &ItemId) -> Option<usize> {
        self.positions.get(item).copied()
    }
}
