//! Literal, read-only Classic index. A section replaces its base and applies
//! only later shallow patches. The same cutoff follows lazy collections.
use cap_std::fs::Dir;
use imagegrid_media::decode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    io::Read,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;
const INDEX: &str = ".ImageGrid";
const ROOT: &str = "root";
const LIMIT: usize = 100_000;
pub struct Index {
    root: Dir,
    index: Dir,
    base: PathBuf,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct View {
    pub version: String,
    pub order: Vec<String>,
    pub current: Option<String>,
    pub base: Option<String>,
    pub ribbons: Map<String, Vec<String>>,
    pub ribbon_order: Vec<String>,
    #[serde(default)]
    pub groups: Map<String, Vec<String>>,
    #[serde(skip)]
    pub tags: Map<String, Vec<String>>,
}
#[derive(Debug, Serialize)]
pub struct Photo {
    pub orientation: Option<u16>,
    pub digest: Option<String>,
    #[serde(skip)]
    path: String,
}
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub date: String,
    pub views: Map<String, View>,
    pub titles: Map<String, String>,
    pub images: Map<String, Photo>,
    pub tags: Map<String, Map<String, Vec<String>>>,
    pub missing: Vec<String>,
    pub warnings: Set<String>,
}
impl Snapshot {
    pub fn fingerprint(&self) -> String {
        hash(&serde_json::to_vec(self).expect("typed snapshot"))
    }
}
fn hash(bytes: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            write!(&mut s, "{b:02x}").unwrap();
            s
        })
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control)
}
fn component(s: &str) -> bool {
    valid(s) && !matches!(s, "." | "..") && !s.contains(['/', '\\', ':'])
}
fn stamp(s: &str) -> bool {
    matches!(s.len(), 14 | 17) && s.bytes().all(|c| c.is_ascii_digit())
}
fn directory(dir: &Dir, name: &str) -> Result<Dir> {
    if !component(name) || !dir.symlink_metadata(name).is_ok_and(|m| m.is_dir()) {
        return Err("Missing or linked Classic directory".into());
    }
    dir.open_dir(name)
        .map_err(|_| "Unreadable Classic directory".into())
}
fn contents(dir: &Dir, file: &str, max: usize) -> Result<Vec<u8>> {
    if !component(file)
        || !dir
            .symlink_metadata(file)
            .is_ok_and(|m| m.is_file() && m.len() <= max as u64)
    {
        return Err("Missing, oversized or linked file".into());
    }
    let mut bytes = Vec::new();
    dir.open(file)
        .map_err(|_| "Cannot open file")?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read file")?;
    if bytes.len() > max {
        return Err("File too large".into());
    }
    Ok(bytes)
}
fn entries(dir: &Dir, budget: &mut usize) -> Result<Vec<(String, bool)>> {
    let mut names = vec![];
    for e in dir.entries().map_err(|_| "Cannot list Classic index")? {
        *budget = budget.checked_sub(1).ok_or("Too many index entries")?;
        let e = e.map_err(|_| "Bad directory entry")?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| "Invalid filename")?;
        names.push((name, e.file_type().map_err(|_| "Bad entry")?.is_dir()))
    }
    names.sort();
    Ok(names)
}
fn published(dir: &Dir, dates: &Set<&str>, depth: u8, budget: &mut usize) -> Result<()> {
    if depth > 32 {
        return Err("Index nesting too deep".into());
    }
    for (n, sub) in entries(dir, budget)? {
        if n.starts_with('.') {
            continue;
        }
        if sub {
            published(&directory(dir, &n)?, dates, depth + 1, budget)?
        } else if n.ends_with(".json")
            && let Some((date, _)) = n.split_once('-')
            && dates.contains(date)
        {
            return Err(format!(
                "Unfinished save {date}. Choose an earlier revision"
            ));
        }
    }
    Ok(())
}
fn split(name: &str) -> Option<(&str, &str, bool)> {
    let stem = name.strip_suffix(".json")?;
    if stem.starts_with('.') {
        return None;
    }
    if let Some((date, key)) = stem.split_once('-') {
        if !stamp(date) {
            return None;
        }
        return Some((
            date,
            key.strip_suffix("-diff").unwrap_or(key),
            key.ends_with("-diff"),
        ));
    }
    Some(("", stem, false))
}
struct Budget {
    bytes: usize,
    entries: usize,
}
fn sections(dir: &Dir, at: &str, budget: &mut Budget) -> Result<Map<String, Value>> {
    let files = entries(dir, &mut budget.entries)?;
    let markers = files
        .iter()
        .filter_map(|(n, _)| n.strip_prefix(".saving-"))
        .filter(|d| *d <= at && d.bytes().all(|c| c.is_ascii_digit()))
        .collect::<Set<_>>();
    if !markers.is_empty() {
        published(dir, &markers, 0, &mut budget.entries)?
    }
    let mut plans = Map::<&str, Vec<(&str, &str, bool)>>::new();
    for (n, _) in &files {
        if let Some((date, key, diff)) = split(n)
            && date <= at
        {
            plans.entry(key).or_default().push((date, n, diff))
        }
    }
    let mut out = Map::new();
    for (key, mut plan) in plans {
        plan.sort();
        let start = plan.iter().rposition(|(_, _, d)| !*d);
        if start.is_none() && !matches!(key, "sort_order" | "sort_cache") {
            return Err(format!("Missing base snapshot for {key}"));
        }
        let mut value = None;
        for (_, name, diff) in &plan[start.unwrap_or_default()..] {
            let bytes = contents(dir, name, budget.bytes).map_err(|e| format!("{name}: {e}"))?;
            budget.bytes -= bytes.len();
            let patch: Value =
                serde_json::from_slice(&bytes).map_err(|_| format!("Invalid JSON in {name}"))?;
            if (*diff || matches!(key, "data" | "images" | "sort_order" | "sort_cache"))
                && !patch.is_object()
            {
                return Err(format!("Expected object in {name}"));
            }
            if let Some(Value::Object(base)) = &mut value {
                base.extend(patch.as_object().ok_or("Invalid delta")?.clone())
            } else if value.is_some() {
                return Err(format!("Invalid delta base for {key}"));
            } else {
                value = Some(patch)
            }
        }
        out.insert(key.into(), value.ok_or("Missing section")?);
    }
    Ok(out)
}

fn parse_view(mut data: Map<String, Value>, warnings: &mut Set<String>) -> Result<View> {
    let layout = data.remove("data").ok_or("Missing data section")?;
    if layout["version"] != "3.1" {
        return Err("Unsupported Classic version. Expected 3.1".into());
    }
    let mut v: View = serde_json::from_value(layout.clone()).map_err(|_| "Invalid 3.1 layout")?;
    let ids = v.order.iter().collect::<Set<_>>();
    let ribbons = v.ribbon_order.iter().collect::<Set<_>>();
    let mut visible = Set::new();
    if ids.len() != v.order.len()
        || ids.len() > LIMIT
        || ids.iter().any(|id| !valid(id))
        || v.current.as_ref().is_some_and(|id| !ids.contains(id))
        || v.base.as_ref().is_some_and(|id| !ribbons.contains(id))
        || ribbons.len() != v.ribbon_order.len()
        || v.ribbons.len() != ribbons.len()
        || v.ribbons.iter().any(|(id, items)| {
            !valid(id)
                || !ribbons.contains(id)
                || items.iter().any(|i| !ids.contains(i) || !visible.insert(i))
        })
    {
        return Err("Invalid ribbon membership, focus or order".into());
    }
    let mut grouped = Set::new();
    for (cover, children) in &v.groups {
        if !ids.contains(cover)
            || children
                .iter()
                .any(|c| !ids.contains(c) || v.groups.contains_key(c) || !grouped.insert(c))
        {
            return Err("Unsupported nested or inconsistent group".into());
        }
    }
    let tags = data
        .remove("tags")
        .unwrap_or_else(|| layout["tags"].clone());
    if !tags.is_null() {
        v.tags = serde_json::from_value(tags.get("tags").unwrap_or(&tags).clone())
            .map_err(|_| "Invalid tags")?;
    }
    for (key, tag) in [("marked", "marked"), ("bookmarked", "bookmark")] {
        if let Some(mut raw) = data.remove(key) {
            if key == "bookmarked" {
                raw = raw.get_mut(0).ok_or("Invalid bookmark list")?.take()
            }
            let values: Vec<String> = serde_json::from_value(raw).map_err(|_| "Invalid marks")?;
            v.tags.entry(tag.into()).or_default().extend(values)
        }
    }
    for (tag, values) in &mut v.tags {
        if !valid(tag) || values.iter().any(|id| !ids.contains(id)) {
            return Err("Tag on unknown image".into());
        }
        let mut seen = Set::new();
        values.retain(|v| seen.insert(v.clone()));
    }
    for key in data.keys() {
        warnings.insert(format!("Section {key}"));
    }
    for k in layout.as_object().ok_or("Invalid layout")?.keys() {
        if !matches!(
            k.as_str(),
            "version"
                | "order"
                | "current"
                | "base"
                | "ribbons"
                | "ribbon_order"
                | "groups"
                | "tags"
        ) {
            warnings.insert(format!("data.{k}"));
        }
    }
    Ok(v)
}

impl Index {
    pub fn open(path: &Path) -> Result<Self> {
        let base = if path.file_name().is_some_and(|s| s == INDEX) {
            path.parent().ok_or("Missing parent")?
        } else {
            path
        };
        let base = if base.as_os_str().is_empty() {
            Path::new(".")
        } else {
            base
        };
        if !base.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err("Select a real Classic folder".into());
        }
        let base = base
            .canonicalize()
            .map_err(|_| "Cannot open Classic root")?;
        let root = Dir::open_ambient_dir(&base, cap_std::ambient_authority())
            .map_err(|_| "Cannot open Classic root")?;
        let index = directory(&root, INDEX)?;
        Ok(Self { root, index, base })
    }
    pub fn root(&self) -> &Path {
        &self.base
    }
    pub fn revisions(&self) -> Result<Vec<String>> {
        let mut dates = Set::new();
        for (n, _) in entries(&self.index, &mut { LIMIT })? {
            if let Some((d, _, _)) = split(&n) {
                dates.insert(if d.is_empty() {
                    ROOT.to_owned()
                } else {
                    d.to_owned()
                });
            }
        }
        if dates.is_empty() {
            return Err("No Classic revisions".into());
        }
        let undated = dates.remove(ROOT);
        let mut dates = dates.into_iter().rev().collect::<Vec<_>>();
        if undated {
            dates.push(ROOT.into())
        }
        Ok(dates)
    }
    fn file(&self, name: &str) -> Result<Vec<u8>> {
        let normalized = name.replace('\\', "/");
        let mut parts = normalized.split('/').filter(|p| *p != ".").peekable();
        let mut dir = self.root.try_clone().map_err(|_| "Unavailable root")?;
        while let Some(part) = parts.next() {
            if !component(part) || part.eq_ignore_ascii_case(INDEX) {
                break;
            }
            if parts.peek().is_none() {
                return contents(&dir, part, decode::MAX_BYTES);
            }
            dir = directory(&dir, part)?;
        }
        Err("Unsafe or empty original path".into())
    }
    pub fn original(&self, photo: &Photo) -> Result<Vec<u8>> {
        if photo.digest.is_none() {
            return Err("Missing original".into());
        }
        let bytes = self.file(&photo.path)?;
        if Some(&hash(&bytes)) != photo.digest.as_ref() {
            return Err("Original changed after preview".into());
        }
        Ok(bytes)
    }
    pub fn read(&self, at: &str) -> Result<Snapshot> {
        if !self.revisions()?.iter().any(|d| d == at) {
            return Err("Unknown Classic revision".into());
        }
        let cutoff = if at == ROOT { "" } else { at };
        let mut budget = Budget {
            bytes: 64 * 1024 * 1024,
            entries: LIMIT,
        };
        let mut data = sections(&self.index, cutoff, &mut budget)?;
        let images = data.remove("images").ok_or("Missing images section")?;
        if images
            .get("version")
            .is_some_and(|v| v != "3.0" && v != "3.1")
        {
            return Err("Unsupported images version".into());
        }
        let collections = data.remove("collections").unwrap_or(serde_json::json!({}));
        let mut warnings = Set::new();
        let main = parse_view(data, &mut warnings)?;
        let mut photos = Map::new();
        let mut missing = Vec::new();
        for gid in &main.order {
            let info = &images[gid];
            if !info.is_object() || info.get("id").is_some_and(|id| id != gid) {
                return Err("Missing or inconsistent image metadata".into());
            }
            let path = info["path"].as_str().unwrap_or("").to_string();
            let orientation = if info["orientation"].is_null() {
                None
            } else {
                Some(match info["orientation"].as_u64() {
                    Some(d @ (0 | 90 | 180 | 270)) => d as u16,
                    _ => return Err("Unsupported rotation".into()),
                })
            };
            for key in info.as_object().ok_or("Bad image")?.keys() {
                if !matches!(key.as_str(), "id" | "path" | "orientation" | "name" | "ext") {
                    warnings.insert(format!("images.{key}"));
                }
            }
            let digest = match self.file(&path) {
                Ok(bytes) if let Ok(format) = decode::format(&bytes) => {
                    let digest = hash(&bytes);
                    match decode::decode(bytes.into(), format) {
                        Ok(_) => Some(digest),
                        Err(decode::Error::Busy | decode::Error::Timeout) => {
                            return Err(
                                "Decoder temporarily unavailable. Retry this snapshot".into()
                            );
                        }
                        Err(_) => None,
                    }
                }
                _ => None,
            };
            if digest.is_none() {
                missing.push(gid.clone())
            }
            photos.insert(
                gid.clone(),
                Photo {
                    orientation,
                    digest,
                    path,
                },
            );
        }
        let mut views = Map::from([("main".to_owned(), main)]);
        let mut titles = Map::from([("main".to_owned(), "Classic".to_owned())]);
        for (id, m) in collections.as_object().ok_or("Invalid collections")? {
            if m == false {
                continue;
            }
            if !component(id) || id == "main" || id.starts_with('.') || views.len() > 1024 {
                return Err("Unsupported collection ID".into());
            }
            let title = m
                .as_str()
                .or_else(|| m["title"].as_str())
                .filter(|s| valid(s))
                .ok_or("Missing collection title")?;
            let dir = directory(&directory(&self.index, "collections")?, id)?;
            let view = parse_view(sections(&dir, cutoff, &mut budget)?, &mut warnings)?;
            if view.order.iter().any(|id| !photos.contains_key(id)) {
                return Err("Unknown collection member".into());
            }
            views.insert(id.clone(), view);
            titles.insert(id.clone(), title.into());
        }
        let tags = views
            .iter()
            .map(|(k, v)| (k.clone(), v.tags.clone()))
            .collect();
        Ok(Snapshot {
            date: at.into(),
            views,
            titles,
            images: photos,
            tags,
            missing,
            warnings,
        })
    }
}
