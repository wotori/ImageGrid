use imagegrid_storage::{
    classic::{Index, preview},
    project::{Error, Project},
};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

const STALE: &str = "Снимок устарел. Выберите папку заново.";
#[derive(Default, Clone)]
pub struct Classic(Arc<Mutex<Option<Choice>>>);
struct Choice {
    index: Index,
    key: String,
    approved: Option<(String, String, String)>,
}
impl Classic {
    pub fn pick(&self, path: &Path) -> Result<Value, String> {
        let index = Index::open(path)
            .map_err(|_| "Выберите папку съёмки или её каталог .ImageGrid без ссылок.")?;
        let key = Uuid::new_v4().to_string();
        let dates = index
            .revisions()
            .map_err(|_| "В папке нет доступных снимков Classic.")?;
        let reply = json!({"key":key,"dates":dates});
        *self.0.lock().map_err(|_| STALE)? = Some(Choice {
            index,
            key,
            approved: None,
        });
        Ok(reply)
    }
    pub fn cancel(&self, key: &str) {
        if let Ok(mut g) = self.0.lock() {
            g.take_if(|c| c.key == key);
        }
    }
    pub fn preview(&self, key: &str, date: &str) -> Result<Value, String> {
        let mut g = self.0.lock().map_err(|_| STALE)?;
        let c = g.as_mut().filter(|v| v.key == key).ok_or(STALE)?;
        c.approved = None;
        let s = c.index.read(date).map_err(|msg| {
            if msg.starts_with("Decoder temporarily") {
                "Не удалось закончить проверку фотографий. Повторите выбор снимка."
            } else if msg.starts_with("Unfinished") {
                "Запись снимка прервалась."
            } else if msg.contains("version") {
                "Поддерживаются только архивы Classic 3.1."
            } else if msg.starts_with("Missing base") {
                "Нет исходного снимка для изменений."
            } else {
                "Структура или данные снимка повреждены либо не поддерживаются."
            }
        })?;
        let ticket = Uuid::new_v4().to_string();
        let mut report = preview(&s);
        c.approved = Some((ticket.clone(), date.to_string(), s.fingerprint()));
        report["ticket"] = ticket.into();
        Ok(report)
    }
    pub fn commit(&self, key: &str, ticket: &str, dest: &Path) -> Result<(), String> {
        let c = self
            .0
            .lock()
            .map_err(|_| STALE)?
            .take_if(|v| v.key == key && v.approved.as_ref().is_some_and(|t| t.0 == ticket))
            .ok_or(STALE)?;
        let (_, date, fp) = c.approved.ok_or(STALE)?;
        Project::import_classic(&c.index, &date, Some(&fp), dest).map_err(|e| match e {
            Error::UnsafePath => "Выберите отдельную папку вне архива Classic.".to_string(),
            Error::InvalidInput(_) => STALE.to_string(),
            other => crate::session::explain(other),
        })?;
        Ok(())
    }
}
