//! Input authority stays in the native session. The renderer can only choose
//! a picker kind, confirm a specific preview token or reference an existing card.
use crate::session::{CLOSED, Session};
use imagegrid_media::thumbnail;
use imagegrid_storage::import::{Batch, Summary};
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{
    Condvar, Mutex,
    atomic::{AtomicU64, Ordering},
};
use uuid::Uuid;

#[derive(Default)]
pub struct Media {
    generation: AtomicU64,
    pending: Mutex<Option<(String, Batch)>>,
    dropped: Mutex<Vec<PathBuf>>,
    ready: Mutex<Option<tauri::ipc::Channel<()>>>,
    cache: Mutex<VecDeque<Entry>>,
}
struct Entry {
    digest: String,
    rotation: Option<u16>,
    orientation: u8,
    side: u32,
    bytes: Vec<u8>,
}
#[derive(Serialize)]
pub struct Preview {
    pub session: String,
    pub token: String,
    #[serde(flatten)]
    pub summary: Summary,
}

impl Media {
    // Send only a wake-up, never filesystem paths. Rust retains the chosen
    // paths and the renderer can ask for a preview in this session only.
    pub fn watch(&self, ready: tauri::ipc::Channel<()>) -> Result<(), String> {
        *self.ready.lock().map_err(|_| CLOSED)? = Some(ready);
        if !self.dropped.lock().map_err(|_| CLOSED)?.is_empty() {
            self.notify();
        }
        Ok(())
    }
    fn notify(&self) {
        if let Ok(ready) = self.ready.lock()
            && let Some(channel) = ready.as_ref()
        {
            let _ = channel.send(());
        }
    }
    pub fn dropped(&self, paths: Vec<PathBuf>) {
        if let Ok(mut dropped) = self.dropped.lock() {
            *dropped = paths;
        }
        self.notify();
    }
    pub fn take_drop(&self) -> Vec<PathBuf> {
        self.dropped
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default()
    }
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut pending) = self.pending.lock() {
            *pending = None;
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

impl Session {
    pub fn preview(&self, paths: Vec<PathBuf>, generation: u64) -> Result<Preview, String> {
        let cancelled = || self.closed() || self.media.generation() != generation;
        let batch = self.with_project(|p| p.preview_import(&paths, &cancelled))?;
        let mut pending = self.media.pending.lock().map_err(|_| CLOSED)?;
        if cancelled() {
            return Err(CLOSED.into());
        }
        let token = Uuid::new_v4().to_string();
        let summary = batch.summary.clone();
        *pending = Some((token.clone(), batch));
        Ok(Preview {
            session: self.key.clone(),
            token,
            summary,
        })
    }

    pub fn import(&self, token: &str) -> Result<usize, String> {
        let generation = self.media.generation();
        let (_, batch) = self
            .media
            .pending
            .lock()
            .map_err(|_| CLOSED)?
            .take_if(|(key, _)| key == token)
            .ok_or("Предпросмотр устарел. Выберите файлы заново.")?;
        let cancelled = || self.closed() || self.media.generation() != generation;
        self.with_project(|p| {
            p.commit_import(token, batch, &cancelled)
                .map(|r| r.added.len())
        })
    }

    pub fn relink(&self, item: &str, path: &Path) -> Result<(), String> {
        self.with_project(|p| p.relink(item, path))
    }

    pub fn preview_png(&self, item: &str, side: u32) -> Result<Vec<u8>, String> {
        let _slot = Slot::acquire()?;
        let (blob, rotation) =
            self.with_project(|p| Ok((p.item_blob(item)?, p.rotation(item)?)))?;
        // Two Classic entries can rotate the same original differently.
        let key = |entry: &Entry| {
            entry.digest == blob.digest && entry.side == side && entry.rotation == rotation
        };
        if let Some(hit) = self
            .media
            .cache
            .lock()
            .map_err(|_| CLOSED)?
            .iter()
            .find(|e| key(e))
        {
            if self.closed() {
                return Err(CLOSED.into());
            }
            return Ok(hit.bytes.clone());
        }
        let bytes = self.with_project(|p| p.photo_bytes(item))?;
        let result = thumbnail::render_rotated(bytes.into(), side, rotation)
            .map_err(|_| "Миниатюра недоступна.")?;
        let mut cache = self.media.cache.lock().map_err(|_| CLOSED)?;
        if self.closed() {
            return Err(CLOSED.into());
        }
        cache.retain(|e| !key(e) || e.orientation != result.orientation);
        cache.push_front(Entry {
            digest: blob.digest,
            rotation,
            orientation: result.orientation,
            side,
            bytes: result.png.clone(),
        });
        let mut total: usize = cache.iter().map(|e| e.bytes.len()).sum();
        while cache.len() > 60 || total > 16 * 1024 * 1024 {
            total -= cache
                .pop_back()
                .expect("nonempty thumbnail cache")
                .bytes
                .len();
        }
        Ok(result.png)
    }
}

// Bound native decoding even when several windows or pages submit requests.
static RUNNING: Mutex<usize> = Mutex::new(0);
static FREE: Condvar = Condvar::new();
struct Slot;
impl Slot {
    fn acquire() -> Result<Self, String> {
        let mut active = FREE
            .wait_while(RUNNING.lock().map_err(|_| CLOSED)?, |n| *n >= 2)
            .map_err(|_| CLOSED)?;
        *active += 1;
        Ok(Self)
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut active) = RUNNING.lock() {
            *active -= 1;
            FREE.notify_one();
        }
    }
}
