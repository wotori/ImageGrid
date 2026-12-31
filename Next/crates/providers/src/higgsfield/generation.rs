//! Projection of synthetic MCP responses. The normalized cassette has no raw
//! transport payloads and cannot register a live tool or a download endpoint.
use crate::{
    Call, Error, Model, mock,
    simulation::{SCHEMA, UNIT, scope},
};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const RECORD: &str = include_str!("../../../../tests/fixtures/generation/recovery/s3.json");
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    schema: String,
    workspace: String,
    operations: BTreeMap<String, Vec<String>>,
    catalog: Catalog,
    upload: Upload,
    estimate: Estimate,
    submission: Submission,
    pub(crate) job: Job,
    result: Output,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    id: String,
    aspects: Vec<String>,
    max_count: u8,
    roles: Vec<String>,
    max_refs: u8,
    seed: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    content_type: String,
    confirmed: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Estimate {
    credits: u64,
    credits_exact: u64,
    capped: bool,
    unit: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    status: String,
    id_prefix: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Job {
    status: String,
    pub model: String,
    pub credits: u64,
    pub retry_after: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    id_prefix: String,
    content_type: String,
    source: String,
}

impl Replay {
    pub fn parse(raw: &str) -> Result<Self, Error> {
        let r: Self = serde_json::from_str(raw).map_err(|_| Error::Invalid)?;
        if r.schema != SCHEMA
            || r.workspace != scope().workspace.0
            || r.catalog.id != mock::MODEL
            || r.job.model != mock::MODEL
            || r.estimate.unit != UNIT
            || !r.estimate.capped
            || r.estimate.credits == 0
            || r.estimate.credits_exact != r.estimate.credits
            || r.job.credits > r.estimate.credits
            || r.job.status != "completed"
            || r.submission.status != "queued"
            || r.submission.id_prefix != "s3-"
            || r.result.id_prefix != "s3-result-"
            || r.result.content_type != "image/png"
            || r.result.source != "local-poster"
            || r.upload.content_type != "image/png"
            || !r.upload.confirmed
            || r.model()
                != (Model {
                    credits: Some(r.estimate.credits),
                    ..mock::model()
                })
        {
            return Err(Error::Invalid);
        }
        let required: &[(&str, &[&str])] = &[
            ("models_list", &["type"]),
            (
                "media_upload",
                &["content_type", "filename", "workspace_id"],
            ),
            ("media_confirm", &["media_ids", "type", "workspace_id"]),
            ("estimate_image_cost", &["params"]),
            ("generate_image", &["params"]),
            ("jobs_wait", &["jobs", "timeout_seconds"]),
        ];
        if r.operations.len() != required.len()
            || required
                .iter()
                .any(|(name, fields)| !r.operations.get(*name).is_some_and(|v| v == fields))
        {
            return Err(Error::Invalid);
        }
        Ok(r)
    }
    pub fn supports(&self, call: Call) -> bool {
        matches!(
            call,
            Call::Catalog
                | Call::Attach
                | Call::Estimate
                | Call::Submit
                | Call::Status
                | Call::Download
        )
    }
    pub fn model(&self) -> Model {
        let c = &self.catalog;
        Model {
            id: c.id.clone(),
            aspects: c.aspects.clone(),
            roles: c.roles.clone(),
            max_count: c.max_count,
            max_refs: c.max_refs,
            seed: c.seed,
            credits: Some(self.estimate.credits_exact),
        }
    }
}

/// Only the narrow image subset is projected. Never pass through provider JSON.
/// Creative roles stay ordered in the project. Wire references are images.
pub fn params(
    request: &crate::Request,
    hashes: &[String],
    one_slot: bool,
) -> Result<serde_json::Value, Error> {
    mock::model().validate(request)?;
    if request.roles.len() != hashes.len()
        || hashes
            .iter()
            .any(|h| h.len() != 64 || !h.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err(Error::Invalid);
    }
    let medias = hashes
        .iter()
        .map(|h| serde_json::json!({"role":"image","value":format!("s3-media-{h}")}))
        .collect::<Vec<_>>();
    Ok(
        serde_json::json!({"params":{"model":request.model,"prompt":request.prompt,"aspect_ratio":request.params.aspect,"count":if one_slot {1}else{request.params.count},"medias":medias}}),
    )
}
