//! Pure versioning and composition rules. No project I/O or account state.
use imagegrid_providers::{Parameters, Request, mock::MODEL};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const BRIEF: [&str; 5] = ["task", "format", "direction", "palette", "constraints"];
pub const BLOCKS: [&str; 6] = [
    "style",
    "subject",
    "composition",
    "light",
    "camera",
    "change",
];
// Missing key, None and Some("") are distinct.
pub type Fields = BTreeMap<String, Option<String>>;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    pub fields: Fields,
    pub pins: BTreeSet<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefRevision {
    pub id: u32,
    pub parent: Option<u32>,
    pub restored_from: Option<u32>,
    pub value: Brief,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub project: String,
    pub item: String,
    pub version: String,
    pub role: String,
    pub note: String,
    pub attach: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    pub title: String,
    pub brief: Option<u32>,
    pub language: String,
    pub blocks: Fields,
    pub pins: BTreeSet<String>,
    pub exclude: BTreeSet<String>,
    pub keep: String,
    pub model: String,
    pub params: Parameters,
    pub refs: Vec<Reference>,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            id: "main".into(),
            title: "Эскиз 1".into(),
            brief: None,
            language: "ru".into(),
            blocks: Fields::new(),
            pins: BTreeSet::new(),
            exclude: BTreeSet::new(),
            keep: String::new(),
            model: MODEL.into(),
            params: Parameters::default(),
            refs: vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notebook {
    pub working: Brief,
    pub active: String,
    pub drafts: Vec<Draft>,
    pub templates: Vec<Draft>,
}
impl Default for Notebook {
    fn default() -> Self {
        Self {
            working: Brief::default(),
            active: "main".into(),
            drafts: vec![Draft::default()],
            templates: vec![],
        }
    }
}
fn text(fields: &Fields, key: &str) -> Option<String> {
    fields
        .get(key)?
        .as_ref()
        .filter(|v| !v.is_empty())
        .map(|s| s.replace("\r\n", "\n").replace('\r', "\n"))
}
impl Draft {
    pub fn compose(&self, brief: &Brief) -> Request {
        let parts = BRIEF
            .iter()
            .filter(|k| !self.exclude.contains(**k))
            .filter_map(|k| text(&brief.fields, k))
            .chain(
                BLOCKS
                    .iter()
                    .filter(|k| !self.exclude.contains(**k))
                    .filter_map(|k| text(&self.blocks, k)),
            );
        Request {
            model: self.model.clone(),
            params: self.params.clone(),
            prompt: parts.collect::<Vec<_>>().join("\n"),
            roles: self
                .refs
                .iter()
                .filter(|r| r.attach)
                .map(|r| r.role.clone())
                .collect(),
        }
    }
    pub fn branch(&self, id: String) -> Self {
        Self { id, ..self.clone() }
    }
    pub fn differences(&self, other: &Self) -> Vec<String> {
        let mut result = vec![];
        for key in BLOCKS {
            if self.blocks.get(key) != other.blocks.get(key) {
                result.push(key.into())
            }
        }
        for (k, v) in [
            ("brief", self.brief != other.brief),
            ("language", self.language != other.language),
            ("exclude", self.exclude != other.exclude),
            ("refs", self.refs != other.refs),
            ("model", self.model != other.model),
            ("params", self.params != other.params),
        ] {
            if v {
                result.push(k.into())
            }
        }
        result
    }
}
impl Notebook {
    pub fn current(&self) -> Option<&Draft> {
        self.drafts.iter().find(|d| d.id == self.active)
    }
    pub fn valid_after(&self, old: &Self) -> bool {
        let mut ids = BTreeSet::new();
        self.current().is_some()
            && self.drafts.len() <= 64
            && self.templates.len() <= 64
            && old.templates.iter().all(|t| self.templates.contains(t))
            && self
                .working
                .fields
                .keys()
                .chain(self.working.pins.iter())
                .all(|k| BRIEF.contains(&k.as_str()))
            && old
                .working
                .pins
                .iter()
                .all(|k| old.working.fields.get(k) == self.working.fields.get(k))
            && self.drafts.iter().chain(&self.templates).all(|d| {
                !d.id.is_empty()
                    && ids.insert(&d.id)
                    && d.refs.len() <= 2
                    && d.blocks.keys().all(|k| BLOCKS.contains(&k.as_str()))
                    && d.pins.iter().all(|k| {
                        BLOCKS.contains(&k.as_str())
                            || ["model", "params", "refs", "brief"].contains(&k.as_str())
                    })
                    && d.exclude
                        .iter()
                        .all(|k| BRIEF.contains(&k.as_str()) || BLOCKS.contains(&k.as_str()))
            })
            && old.drafts.iter().all(|prev| {
                self.drafts
                    .iter()
                    .find(|d| d.id == prev.id)
                    .is_some_and(|next| {
                        let diff = prev.differences(next);
                        prev.pins.iter().all(|k| {
                            !diff.contains(k)
                                && prev.exclude.contains(k) == next.exclude.contains(k)
                                && (k != "brief"
                                    || BRIEF.iter().all(|field| {
                                        prev.exclude.contains(*field)
                                            == next.exclude.contains(*field)
                                    }))
                        })
                    })
            })
    }
}
pub mod run;
