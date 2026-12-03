//! Finding issues the way `taskapp issue list` and `taskapp issue similar` do.

use serde_json::{Value, json};
use taskapp_core::{issue_list, issue_list::Names, references, search};

use crate::tools::{Res, Row, Server, arg, ce, ok, opt};

pub const TOOLS: &[Row] = &[
    (
        "list_issues",
        "Issues filtered like `taskapp issue list`, most urgent first, as short rows (key, priority, status, project, labels, created, updated, title). Args (all optional): project, status, not_status, priority, label (each a name or id, a list, or a comma-separated text), open (true leaves out finished and canceled), sort (created or updated, newest first), limit.",
        &[],
    ),
    (
        "similar_issues",
        "Open issues that look like a title (optionally plus description), best first; run before filing to avoid a duplicate. Args: text, project (name or id, optional), limit (default 5).",
        &["text"],
    ),
];

/// Argument names only these tools read.
pub const ARGS: &[&str] = &["project", "status", "not_status", "open", "label", "sort"];

const LISTS: &[&str] = &["project", "status", "not_status", "priority", "label"];

pub async fn call(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    if name == "list_issues" {
        let mut q = a.clone();
        if let Some(o) = q.as_object_mut() {
            // A chat writes "Done,Someday" or ["Done"] or 3; the CLI's comma lists, in JSON.
            for k in LISTS {
                if let Some(v) = o.get_mut(*k) {
                    *v = match v.take() {
                        Value::String(t) => json!(t.split(',').map(str::trim).collect::<Vec<_>>()),
                        Value::Number(n) => json!([n.to_string()]),
                        Value::Array(items) => json!(
                            items
                                .into_iter()
                                .map(|i| i.as_str().map_or_else(|| i.to_string(), str::to_owned))
                                .collect::<Vec<_>>()
                        ),
                        other => other,
                    };
                }
            }
        }
        let q: issue_list::ListQuery =
            serde_json::from_value(q).map_err(|e| format!("invalid: arguments: {e}"))?;
        return issue_list::run(db, &q).await.map_err(|e| ce(&e));
    }
    let project = opt::<Value>(a, "project")?
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned));
    let project = references::project(db, project.as_deref())
        .await
        .map_err(|e| ce(&e))?;
    let limit = opt::<u32>(a, "limit")?.unwrap_or(5);
    let found = search::similar(db, &arg::<String>(a, "text")?, project, limit)
        .await
        .map_err(|e| ce(&e))?;
    let names = Names::load(db).await.map_err(|e| ce(&e))?;
    ok(&found
        .iter()
        .map(|i| json!({ "key": i.key, "status": names.status(i), "project": names.project(i), "title": i.title }))
        .collect::<Vec<_>>())
}
