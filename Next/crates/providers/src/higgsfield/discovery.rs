use crate::Call;
use serde::Serialize;
use serde_json::Value;

#[derive(Default, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tools {
    pub workspaces: bool,
    pub projects: bool,
    pub folders: bool,
    pub assets: bool,
    pub prompt: bool,
    pub source: bool,
    pub details: bool,
}
impl Tools {
    pub fn supports(&self, op: Call) -> bool {
        // An exposed method for reading metadata does not prove a download grant.
        matches!(op, Call::Import)
            && self.workspaces
            && self.projects
            && self.folders
            && self.assets
    }
    /// Accept one unambiguous tool per operation. Ignore unknown optional keys.
    /// Unknown mandatory input or a conflicting type disables just this operation.
    pub fn discover(tools: &[Value]) -> Self {
        let has = |name: &str, fields: &[&str]| {
            let mut matches = tools.iter().filter(|v| v["name"] == name);
            let Some(t) = matches.next() else {
                return false;
            };
            if matches.next().is_some()
                || t["annotations"]["destructiveHint"] == true
                || t["annotations"]["readOnlyHint"] == false
            {
                return false;
            }
            let schema = &t["inputSchema"];
            if schema["type"] != "object"
                || ["oneOf", "anyOf", "allOf", "$ref", "if"]
                    .iter()
                    .any(|k| schema.get(*k).is_some())
            {
                return false;
            }
            if let Some(keys) = schema.get("required")
                && !keys.as_array().is_some_and(|a| {
                    a.iter()
                        .all(|v| v.as_str().is_some_and(|s| fields.contains(&s)))
                })
            {
                return false;
            }
            fields.iter().all(|key| {
                let p = &schema["properties"][*key];
                if *key == "placement_ids" {
                    p["type"] == "array" && p["items"]["type"] == "string"
                } else {
                    p["type"] == "string"
                }
            })
        };
        let batch = &["project_id", "placement_ids"];
        Self {
            workspaces: has("list_workspaces", &[]),
            projects: has("list_projects", &[]),
            folders: has("list_folders", &["project_id"]),
            assets: has(
                "list_project_assets",
                &["project_id", "folder_id", "cursor"],
            ),
            prompt: has("get_project_asset_prompt", batch),
            source: has("get_project_asset_source", batch),
            details: has("get_project_asset_details", batch),
        }
    }
}
