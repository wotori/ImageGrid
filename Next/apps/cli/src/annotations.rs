use imagegrid_core::{commands::Operation, model::ItemId, selection::Selection};
use imagegrid_storage::project::Error;
use serde_json::{Value, json};

pub fn annotate(item: ItemId, raw: &str) -> Result<Operation, Error> {
    let value = serde_json::from_str(raw)
        .map_err(|_| Error::InvalidInput("Invalid annotation JSON".into()))?;
    Ok(Operation::Annotate { item, value })
}

pub fn describe(s: &Selection, tag: Option<&str>) -> Result<Value, Error> {
    let mut notes = serde_json::Map::new();
    let mut presentation = serde_json::Map::new();
    let mut ribbons = serde_json::Map::new();
    for r in s.ribbons() {
        let mut ids = Vec::new();
        for item in s.items(&r.id)? {
            let note = s.annotation(item)?;
            if tag.is_some_and(|t| !note.is_some_and(|n| n.tags.contains(t))) {
                continue;
            }
            ids.push(item);
            if let Some(n) = note {
                notes.insert(item.as_str().into(), json!(n));
            }
        }
        let mut order = s.presentation(&r.id)?;
        if tag.is_some() {
            let matches: std::collections::HashSet<_> = ids.iter().copied().collect();
            order.retain(|i| matches.contains(i));
        }
        ribbons.insert(r.id.as_str().into(), json!(ids));
        presentation.insert(r.id.as_str().into(), json!(order));
    }
    Ok(
        json!({"selection":s.id(),"focus":s.focus(),"base":s.base(),"ribbons":ribbons,"presentation":presentation,"annotations":notes}),
    )
}
