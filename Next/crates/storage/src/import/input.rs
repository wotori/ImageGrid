use super::{Card, Content, plan::extension};
use imagegrid_core::model::Interval;
use imagegrid_media::decode::{Format, MAX_BYTES, decode};
use serde::Deserialize;
use std::{collections::HashSet, fs::File, io::Read, path::Path, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transcript {
    source: String,
    duration_ms: i64,
    items: Vec<Line>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    title: String,
    text: String,
    start_ms: i64,
    end_ms: i64,
}

fn transcript(bytes: &[u8]) -> Result<Content, String> {
    let doc: Transcript = serde_json::from_slice(bytes).map_err(|e| {
        format!(
            "Invalid UTF-8 transcript at line {}, column {} ({e})",
            e.line(),
            e.column()
        )
    })?;
    if doc.source.trim().is_empty()
        || !(1..(1 << 53)).contains(&doc.duration_ms)
        || doc.items.is_empty()
    {
        return Err("Expected source, positive durationMs and nonempty items".into());
    }
    let mut ids = HashSet::new();
    let mut cards = Vec::new();
    for (index, line) in doc.items.into_iter().enumerate() {
        let n = index + 1;
        if line.id.trim().is_empty()
            || line.id.chars().any(char::is_control)
            || line.id.len() > 256
            || !ids.insert(line.id.clone())
        {
            return Err(format!("Item {n} has an invalid or duplicate ID"));
        }
        if line.text.trim().is_empty() || line.title.trim().is_empty() {
            return Err(format!("Item {n} needs a title and text"));
        }
        if Interval::new(line.start_ms, line.end_ms).is_err() || line.end_ms > doc.duration_ms {
            return Err(format!(
                "Item {n} requires 0 <= startMs < endMs <= durationMs"
            ));
        }
        cards.push(Card {
            id: Some(line.id),
            title: line.title,
            text: Some(line.text),
            range: Some((line.start_ms, line.end_ms)),
        });
    }
    Ok(Content {
        label: doc.source,
        duration: Some(doc.duration_ms),
        size: None,
        cards,
    })
}

fn bounded_read(reader: impl Read, size: u64, limit: usize) -> Result<Arc<[u8]>, String> {
    if size > limit as u64 {
        return Err(format!("File exceeds {limit} bytes"));
    }
    let mut data = Vec::with_capacity(size as usize);
    reader
        .take(size + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("Read failed ({:?})", e.kind()))?;
    if data.len() as u64 != size {
        return Err("File changed or read was interrupted".into());
    }
    Ok(data.into())
}

pub(super) fn read_file(path: &Path, limit: usize) -> Result<Arc<[u8]>, String> {
    let stat = path
        .symlink_metadata()
        .map_err(|_| "File no longer available")?;
    if !stat.is_file() || path.canonicalize().map_err(|_| "Cannot resolve file")? != path {
        return Err("File replaced or redirected during import".into());
    }
    let file = File::open(path).map_err(|e| format!("Cannot open file ({:?})", e.kind()))?;
    let stat = file.metadata().map_err(|_| "Cannot read file size")?;
    if !stat.is_file() {
        return Err("Expected a regular file".into());
    }
    bounded_read(file, stat.len(), limit)
}

pub(super) fn parse(path: &Path, remaining: &mut usize) -> Result<(Arc<[u8]>, Content), String> {
    let ext = extension(path);
    let json = ext == "json";
    let limit = if json {
        (*remaining).min(8 * 1024 * 1024)
    } else {
        MAX_BYTES
    };
    let data = read_file(path, limit)?;
    if json {
        *remaining -= data.len();
        let doc = transcript(&data)?;
        return Ok((data, doc));
    }
    let format = if ext == "png" {
        Format::Png
    } else {
        Format::Jpeg
    };
    let image =
        decode(data.clone(), format).map_err(|e| format!("Cannot decode {format:?} ({e:?})"))?;
    let title = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok((
        data,
        Content {
            label: title.clone(),
            duration: None,
            size: Some((image.width(), image.height())),
            cards: vec![Card {
                id: None,
                title,
                text: None,
                range: None,
            }],
        },
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_read_never_yields_an_original() {
        assert!(
            super::bounded_read(&b"abc"[..], 8, 10)
                .unwrap_err()
                .contains("interrupted")
        );
        assert!(super::bounded_read(&b"abc"[..], 11, 10).is_err());
    }
}
