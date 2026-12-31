use imagegrid_core::{
    commands::{Command, Operation},
    model::*,
};
use imagegrid_storage::{
    project::{Access, Error, Project},
    window::Window,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;

pub const CLOSED: &str = "Этот проект уже закрыт.";
#[derive(Debug, Serialize)]
pub struct Reply {
    pub session: String,
    #[serde(flatten)]
    pub view: Window,
    pub changed: Vec<String>,
    pub conflict: bool,
    pub replayed: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub session: String,
    pub selection: Option<String>,
    pub offset: u32,
    #[serde(default)]
    pub options: imagegrid_storage::board::DisplayOptions,
    pub action: Action,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    State,
    Window,
    CreateSelection {
        revision: u64,
        id: Option<String>,
        name: Option<String>,
    },
    Reveal {
        revision: u64,
        item: String,
    },
    RenameSelection {
        revision: u64,
        name: String,
    },
    Focus {
        revision: u64,
        item: Option<String>,
    },
    Edit {
        revision: u64,
        id: String,
        edit: Edit,
    },
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    Move {
        item: ItemId,
        target: RibbonId,
    },
    Annotate {
        item: ItemId,
        value: imagegrid_core::selection::Annotation,
    },
    Reposition {
        item: ItemId,
        index: usize,
    },
    Undo,
    Redo,
}

#[derive(Default, Clone)]
pub struct Workspace(Arc<Mutex<Option<Arc<Session>>>>);
pub struct Session {
    pub key: String,
    project: Mutex<Project>,
    pub(crate) simulator: Mutex<crate::studio::Control>,
    index: Mutex<imagegrid_storage::board::Index>,
    closed: AtomicBool,
    pub delivery: crate::delivery::Jobs,
    pub media: crate::media::Media,
}

pub fn explain(err: Error) -> String {
    match err {
        Error::Import(issues) => {
            return issues
                .iter()
                .take(12)
                .map(|issue| format!("{} — {}", issue.file, issue.message))
                .collect::<Vec<_>>()
                .join("\n");
        }
        Error::Io(e) if e.kind() == std::io::ErrorKind::Interrupted => "Операция отменена.",
        Error::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            "Это имя занято. Укажите новую папку."
        }
        Error::Io(e) if e.kind() == std::io::ErrorKind::StorageFull => {
            "Недостаточно места на диске."
        }
        Error::InvalidInput(ref e) if e.starts_with("Remove credentials") => {
            "Уберите ключи доступа и временные ссылки из текста перед экспортом."
        }
        Error::InvalidInput(ref e) if e == "Budget exhausted" => {
            "Недостаточно свободных учебных кредитов."
        }
        Error::InvalidInput(ref e) if e == "Resolve unknown submission first" => {
            "Сначала сверьте исход предыдущего запуска."
        }
        Error::InvalidInput(ref e) if e == "Provider changed" => {
            "Схема провайдера изменилась. Резерв и отправка заблокированы."
        }
        Error::InvalidInput(ref e) if e == "Review required" => {
            "Проверьте подключение и условия. Пересмотрите запрос и получите новую смету."
        }
        Error::Missing => "Карточка или отбор не найдены.",
        Error::UnsafePath => "Недоступная папка или ссылка.",
        Error::UnsupportedSchema(_) => "Неизвестная версия проекта.",
        Error::InvalidBackup => "Сохранить резервную копию не удалось.",
        Error::DamagedBlob => "Файл не прошёл проверку.",
        Error::ReadOnly => "Проект доступен только для чтения.",
        Error::CommandConflict => "Номер действия уже использован.",
        Error::Conflict { .. } => "Проект изменился. Обновите отбор.",
        _ => "Не удалось прочитать или сохранить проект ImageGrid.",
    }
    .into()
}
impl Workspace {
    pub fn drop_files(&self, paths: Vec<std::path::PathBuf>) {
        if let Ok(view) = self.0.lock()
            && let Some(s) = view.as_ref()
        {
            s.media.dropped(paths);
        }
    }

    pub fn open(&self, path: &Path, create: bool) -> Result<Reply, String> {
        let mut project = if create {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Новый проект");
            Project::create(path, &Uuid::new_v4().to_string(), name)
        } else {
            Project::open(path, Access::ReadWrite)
        }
        .map_err(explain)?;
        if create {
            project
                .create_selection(0, "main", "Основной")
                .map_err(explain)?;
        }
        let mut index = Default::default();
        let view = project.board(&mut index, None).map_err(explain)?;
        let key = Uuid::new_v4().to_string();
        let session = Arc::new(Session {
            key: key.clone(),
            project: Mutex::new(project),
            simulator: Default::default(),
            index: Mutex::new(index),
            closed: AtomicBool::new(false),
            delivery: Default::default(),
            media: Default::default(),
        });
        let mut active = self.0.lock().map_err(|_| CLOSED)?;
        if let Some(old) = active.replace(session) {
            old.closed.store(true, Ordering::Release);
        }
        Ok(Reply {
            session: key,
            view,
            changed: Vec::new(),
            conflict: false,
            replayed: false,
        })
    }

    pub fn get(&self, key: &str) -> Result<Arc<Session>, String> {
        self.0
            .lock()
            .map_err(|_| CLOSED)?
            .as_ref()
            .filter(|s| s.key == key)
            .cloned()
            .ok_or_else(|| CLOSED.into())
    }
    pub fn close(&self, key: &str) {
        if let Ok(mut active) = self.0.lock()
            && let Some(s) = active.as_ref()
            && s.key == key
        {
            s.closed.store(true, Ordering::Release);
            *active = None;
        }
    }

    pub fn request(&self, req: Request) -> Result<Reply, String> {
        let session = self.get(&req.session)?;
        session.with_project(|p| {
            let mut changed = Vec::new();
            let mut replayed = false;
            let mut selection = req.selection;
            let id = || selection.as_deref().ok_or(Error::Missing);
            let legacy_page = matches!(req.action, Action::Window) && req.offset != 0;
            let result = match req.action {
                Action::State | Action::Window => Ok(()),
                Action::Focus { revision, item } => p.focus(revision, id()?, item.as_deref()),
                // A studio series is project-wide. A new result can be outside
                // the active Classic collection. Reveal it in the main view
                // without silently adding a member or moving collection focus.
                Action::Reveal { revision, item } => {
                    let from = id()?;
                    match p.focus(revision, from, Some(&item)) {
                        Err(Error::Missing)
                            if from != "main" && p.selections()?.iter().any(|s| s.id == from) =>
                        {
                            let result = p.focus(revision, "main", Some(&item));
                            if result.is_ok() {
                                selection = Some("main".into());
                            }
                            result
                        }
                        result => result,
                    }
                }
                Action::RenameSelection { revision, name } => {
                    p.rename_selection(revision, id()?, name.trim()).map(|_| ())
                }
                Action::CreateSelection { revision, id, name } => {
                    let key = id.unwrap_or_else(|| "main".into());
                    SelectionId::new(&key)?;
                    let result = p.create_selection(
                        revision,
                        &key,
                        name.as_deref().unwrap_or("Основной").trim(),
                    );
                    if result.is_ok() {
                        selection = Some(key);
                    }
                    result.map(|_| ())
                }
                Action::Edit {
                    revision,
                    id: command,
                    edit,
                } => {
                    let operation = match edit {
                        Edit::Move { item, target } => Operation::Move {
                            items: vec![item],
                            target,
                        },
                        Edit::Annotate { item, value } => Operation::Annotate { item, value },
                        Edit::Reposition { item, index } => Operation::Reposition { item, index },
                        Edit::Undo => Operation::Undo,
                        Edit::Redo => Operation::Redo,
                    };
                    let cmd = Command {
                        project: ProjectId::new(&p.metadata()?.id)?,
                        selection: SelectionId::new(id()?)?,
                        id: CommandId::new(&command)?,
                        expected_revision: revision,
                        operation,
                    };
                    p.execute(cmd).map(|result| {
                        replayed = result.replayed;
                        if !replayed {
                            changed = result
                                .receipt
                                .affected
                                .iter()
                                .map(|id| id.as_str().into())
                                .collect();
                        }
                    })
                }
            };
            let conflict = matches!(result, Err(Error::Conflict { .. }));
            if !conflict {
                result?;
            }
            let view = if legacy_page {
                p.window(selection.as_deref(), req.offset.into())?
            } else {
                let mut index = session.index.lock().map_err(|_| Error::InvalidProject)?;
                p.display(&mut index, selection.as_deref(), &req.options)?
            };
            Ok(Reply {
                session: req.session,
                view,
                changed,
                replayed,
                conflict,
            })
        })
    }
}
impl Session {
    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
    pub fn with_project<T>(
        &self,
        job: impl FnOnce(&mut Project) -> Result<T, Error>,
    ) -> Result<T, String> {
        let mut p = self.project.lock().map_err(|_| CLOSED)?;
        if self.closed() {
            return Err(CLOSED.into());
        }
        let result = job(&mut p);
        if self.closed() {
            return Err(CLOSED.into());
        }
        result.map_err(explain)
    }
}
