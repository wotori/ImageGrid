//! One cancellable delivery per session. A folder picker supplies the parent.
//! The renderer can only name a new child, never supply a destination path.
use crate::session::Session;
use imagegrid_storage::export::{Format, Guard, Preview, Step};
use serde::Deserialize;
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
};

const RUNNING: u8 = 0;
const CANCELED: u8 = 1;
const PUBLISHING: u8 = 2;

#[derive(Default)]
pub struct Jobs(Mutex<Option<(String, Arc<AtomicU8>)>>);

impl Jobs {
    pub fn cancel(&self, key: &str) -> bool {
        self.0.lock().ok().is_some_and(|job| {
            job.as_ref().is_some_and(|(id, state)| {
                id == key
                    && state
                        .compare_exchange(RUNNING, CANCELED, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
            })
        })
    }
}

pub struct Job {
    session: Arc<Session>,
    revision: u64,
    status: Arc<AtomicU8>,
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Ok(mut job) = self.session.delivery.0.lock() {
            *job = None
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Final {
        selection: String,
        format: Format,
        presentation: bool,
    },
    Portable,
    History {
        item: String,
    },
}
pub fn folder_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s.trim() == s
        && !s.ends_with('.')
        && !s.starts_with('.')
        && !s.contains(['/', '\\', ':'])
        && !s.chars().any(char::is_control)
        && Path::new(s).file_name() == Some(s.as_ref())
}
impl Job {
    pub fn begin(session: Arc<Session>, key: String, revision: u64) -> Result<Self, String> {
        let status = Arc::new(AtomicU8::new(RUNNING));
        {
            let mut active = session.delivery.0.lock().map_err(|_| "Экспорт прерван.")?;
            if active.is_some() || session.closed() {
                return Err("Проверка или экспорт уже выполняется.".into());
            }
            *active = Some((key, status.clone()));
        }
        Ok(Self {
            session,
            revision,
            status,
        })
    }
    fn proceed(&self, step: Step) -> bool {
        if self.session.closed() {
            return false;
        }
        match step {
            Step::Writing => self.status.load(Ordering::Acquire) == RUNNING,
            Step::Publish => self
                .status
                .compare_exchange(RUNNING, PUBLISHING, Ordering::AcqRel, Ordering::Acquire)
                .is_ok(),
        }
    }
    pub fn preview(&self, selection: Option<&str>) -> Result<Preview, String> {
        self.session.with_project(|p| {
            p.export_preview(
                selection,
                &Guard {
                    revision: Some(self.revision),
                    proceed: &|step| self.proceed(step),
                },
            )
        })
    }
    pub fn write(&self, dest: &Path, target: Target) -> Result<(), String> {
        self.session.with_project(|p| {
            let guard = Guard {
                revision: Some(self.revision),
                proceed: &|step| self.proceed(step),
            };
            match target {
                Target::Final {
                    selection,
                    format,
                    presentation,
                } => p.deliver(&selection, "final", dest, format, presentation, &guard),
                Target::Portable => p.portable_checked(dest, &guard),
                Target::History { item } => p.history_checked(dest, &item, &guard),
            }
            .map(|_| ())
        })
    }
}
