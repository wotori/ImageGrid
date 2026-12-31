use crate::{BriefRevision, Draft};
use imagegrid_providers::{GenerationProvider, Request, Scope, mock::MockProvider};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunSnapshot {
    pub schema: u8,
    pub scope: Scope,
    pub brief: BriefRevision,
    pub draft: Draft,
    pub request: Request,
    /// Indexed like draft.refs. None means an idea only, never a file.
    pub attachments: Vec<Option<String>>,
}
impl RunSnapshot {
    pub fn fingerprint(&self) -> String {
        let data = serde_json::to_vec(self).expect("only string keys in typed snapshot");
        use std::fmt::Write;
        Sha256::digest(data)
            .iter()
            .fold(String::with_capacity(64), |mut s, b| {
                write!(&mut s, "{b:02x}").unwrap();
                s
            })
    }
    pub fn valid_guarded(&self) -> bool {
        self.schema == 2
            && self.scope == imagegrid_providers::simulation::scope()
            && self.valid_content()
    }
    pub fn valid_demo(&self) -> bool {
        self.schema == 1 && self.scope == imagegrid_providers::mock::scope() && self.valid_content()
    }
    fn valid_content(&self) -> bool {
        self.draft.brief == Some(self.brief.id)
            && self.request == self.draft.compose(&self.brief.value)
            && self.draft.refs.len() == self.attachments.len()
            && self.draft.refs.len() <= 2
            && self.draft.refs.iter().zip(&self.attachments).all(|(r, h)| {
                r.attach == h.is_some()
                    && imagegrid_providers::mock::model().roles.contains(&r.role)
                    && h.iter().chain(std::iter::once(&r.version)).all(|v| {
                        v.len() == 64
                            && v.bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    })
            })
            && MockProvider::default().check(&self.request).is_ok()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Actual {
    pub model: Option<String>,
    pub seed: Option<u32>,
    pub credits: Option<u64>,
    pub adjusted_prompt: Option<String>,
}
