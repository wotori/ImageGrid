//! A fixed, in-memory S1 walkthrough. tests/check_demo.py compares the public
//! command with the JSON scenarios without adding a production JSON dependency.

use imagegrid_core::{
    model::*,
    navigation::{Navigator, Step},
    selection::*,
};
use std::sync::Arc;

pub const IDS: [&str; 12] = [
    "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12",
];
pub const TIMES: [i64; 13] = [
    0, 6000, 12000, 16000, 22000, 26000, 32000, 38000, 44000, 49000, 53000, 60000, 66000,
];
const RIBBONS: [&str; 3] = ["material", "candidates", "final"];

pub fn layout(sequence: &Arc<Sequence>, name: &str, levels: [usize; 12]) -> Selection {
    let ribbons = RIBBONS.map(|name| Ribbon {
        id: RibbonId::new(name).unwrap(),
        name: name.into(),
    });
    let base = ribbons[0].id.clone();
    let mut selection = Selection::new(
        SelectionId::new(name).unwrap(),
        Arc::clone(sequence),
        ribbons.into(),
        &base,
    )
    .unwrap();
    for (item, level) in sequence.order().iter().zip(levels) {
        selection
            .move_to(item, &RibbonId::new(RIBBONS[level]).unwrap())
            .unwrap();
    }
    selection
}

fn final_ids(selection: &Selection) -> String {
    selection
        .items(&RibbonId::new("final").unwrap())
        .unwrap()
        .map(ItemId::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

fn show(sequence: Sequence, index: usize, first: (&str, [usize; 12]), second: (&str, [usize; 12])) {
    let order = Arc::new(sequence);
    let mut active = layout(&order, first.0, first.1);
    let other = layout(&order, second.0, second.1);
    let item = &order.order()[index];
    active.focus_on(item).unwrap();
    let before = final_ids(&active);
    let from = active.placement(item).unwrap().clone();
    active
        .move_to(item, &RibbonId::new("final").unwrap())
        .unwrap();
    println!(
        "  {} final: [{}] -> [{}]",
        first.0,
        before,
        final_ids(&active)
    );
    println!(
        "  {}: {} -> {}",
        item.as_str(),
        from.as_str(),
        active.placement(item).unwrap().as_str()
    );
    println!(
        "  {}: {} remains in {}",
        second.0,
        item.as_str(),
        other.placement(item).unwrap().as_str()
    );
    let view = Navigator::new(&active, 0);
    let left = view
        .source_neighbor(Step::Previous)
        .map(ItemId::as_str)
        .unwrap_or("boundary");
    let right = view
        .source_neighbor(Step::Next)
        .map(ItemId::as_str)
        .unwrap_or("boundary");
    println!("  source: {} < {} > {}", left, item.as_str(), right);
}

pub fn interview() -> Sequence {
    let ids = IDS.map(|id| ItemId::new(id).unwrap());
    let source = Source {
        id: SourceId::new("interview-01").unwrap(),
        duration_ms: Some(66000),
    };
    let cuts = ids.iter().enumerate().map(|(i, id)| Item {
        id: id.clone(),
        source: source.id.clone(),
        interval: Some(Interval::new(TIMES[i], TIMES[i + 1]).unwrap()),
    });
    let interview = Catalog::new(ProjectId::new("city").unwrap(), [source.clone()], cuts).unwrap();
    interview
        .sequence(SequenceId::new("cuts").unwrap(), ids.to_vec())
        .unwrap()
}

pub const TEASER: (&str, [usize; 12]) = ("teaser", [0, 2, 0, 1, 0, 1, 0, 0, 2, 1, 0, 1]);
pub const FILM: (&str, [usize; 12]) = ("film", [1, 1, 0, 2, 1, 0, 0, 0, 1, 0, 2, 1]);

pub fn run(index: usize) {
    let ids = IDS.map(|id| ItemId::new(id).unwrap());
    let (a, b) = (TIMES[index], TIMES[index + 1]);
    println!("Interview [{a}, {b}) ms");
    show(interview(), index, TEASER, FILM);

    let sources = IDS.map(|id| Source {
        id: SourceId::new(id).unwrap(),
        duration_ms: None,
    });
    let images = ids.iter().zip(&sources).map(|(id, source)| Item {
        id: id.clone(),
        source: source.id.clone(),
        interval: None,
    });
    let posters = Catalog::new(
        ProjectId::new("port").unwrap(),
        sources.iter().cloned(),
        images,
    )
    .unwrap();
    println!("Posters");
    show(
        posters
            .sequence(SequenceId::new("designs").unwrap(), ids.to_vec())
            .unwrap(),
        index,
        ("print", [1, 0, 1, 2, 0, 1, 0, 0, 1, 2, 0, 0]),
        ("screen", [0, 2, 0, 1, 1, 2, 0, 0, 0, 1, 0, 1]),
    );
}
