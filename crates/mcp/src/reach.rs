//! Reaching everything else: the app's whole operation table (as `taskapp api`), images, projects and the guide.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use taskapp_core::{
    ChangeSource, CommentId, IssuePatch, ProjectId, api, attachments, comments, issues, projects,
};

use crate::tools::{Res, Row, Server, arg, ce, opt, src};

pub const TOOLS: &[Row] = &[
    (
        "guide",
        "How the owner uses Cairn: labels, statuses, filing rules, and where to look next. Read it before filing or changing issues. No args.",
        &[],
    ),
    (
        "api_list",
        "Names of every app operation (the same table as `taskapp api list`). Use for anything no other tool covers.",
        &[],
    ),
    (
        "api_describe",
        "An app operation's arguments and result types. Args: name.",
        &["name"],
    ),
    (
        "api_call",
        "Run one app operation with ids, not names. One undoable step. Args: name, args (a JSON object as api_describe shows). Deletes need \"yes\": true in args; backups go only to the usual backup directory; history_mark_seen is the owner's and refused.",
        &["name"],
    ),
    (
        "attach_image",
        "Attach a PNG, JPEG, GIF or WebP image (10 MB at most; check the size first, since a request over about 16 MB gets no reply at all) to an issue's description, or to one of its comments, so it shows inline in the app. Args: key, data (base64), mime (optional; must agree with the bytes), comment_id (optional), alt (optional text).",
        &["key", "data"],
    ),
    (
        "get_project",
        "One project with its milestones, plus the images pasted into its description. Args: id (an id, name or slug).",
        &["id"],
    ),
];

/// Argument names only these tools read.
pub const ARGS: &[&str] = &["args", "data", "mime", "comment_id", "alt"];

/// What `guide` returns; the server instructions say the short form.
pub fn guide() -> Value {
    json!({
        "names": "Every argument that names a status, project, cycle, label, milestone or property takes its id or its exact name (any case). An unknown name is an error listing the close ones.",
        "labels": "Every issue you file gets the label By AI. Work meant for AI to do also gets For AI.",
        "statuses": "Inbox: untriaged. Next: ready to do. Someday: parked. Consideration: ideas the owner is weighing. Delegated: waiting on someone else. Reminder: day-specific. Done, Canceled and Duplicate are finished.",
        "before_filing": "Call similar_issues with the title (and project) first. If an open issue matches, update or comment on it instead of filing a duplicate.",
        "finding": "list_issues filters by project, status, not_status, open, priority and label; search_issues is full text; get_issue reads one issue with its comments; list_comments reads just the comments, with who wrote each.",
        "keys": "Issue keys use the workspace prefix (workspace_status shows it), such as MIT-123; another prefix is an error.",
        "priorities": "1 Urgent, 2 High, 3 Medium, 4 Low, 0 None.",
        "undo": "Each tool call is one undoable step; undo reverses the newest AI step (yours, another agent's or the CLI's), never the owner's work in the app.",
        "everything_else": "api_list, api_describe and api_call reach every app operation, with ids.",
        "examples": [
            {"tool": "list_issues", "args": {"project": "Cairn", "label": "For AI", "open": true}},
            {"tool": "similar_issues", "args": {"text": "Sync stops when Google is off", "project": "Cairn"}},
            {"tool": "create_issue", "args": {"title": "CLI: short imperative title", "project_id": "Cairn", "status_id": "Next", "priority": 3, "label_ids": ["By AI", "For AI"]}},
        ],
    })
}

pub async fn call(s: &Server, name: &str, a: &Value) -> Res<Value> {
    match name {
        "guide" => Ok(guide()),
        "api_list" => Ok(api::names()),
        "api_describe" => api::describe(&arg::<String>(a, "name")?).map_err(|e| ce(&e)),
        "api_call" => {
            let args = opt::<Value>(a, "args")?.unwrap_or_else(|| json!({}));
            let op = arg::<String>(a, "name")?;
            let done = api::call(&s.db, &s.backup_dir, ChangeSource::Agent, &op, args).await;
            done.map_err(|e| ce(&e))
        }
        "attach_image" => attach(s, a).await,
        _ => {
            let id: ProjectId = arg(a, "id")?;
            let all = projects::list(&s.db).await.map_err(|e| ce(&e))?;
            let project = all
                .into_iter()
                .find(|p| p.id == id)
                .ok_or("not found: no such project")?;
            let milestones = projects::list_milestones(&s.db, id).await;
            Ok(json!({ "project": project, "milestones": milestones.map_err(|e| ce(&e))? }))
        }
    }
}

async fn attach(s: &Server, a: &Value) -> Res<Value> {
    let db = &s.db;
    let issue = s.issue_by_key(a, "key").await?;
    let data = arg::<String>(a, "data")?;
    // Refuse before decoding, so an oversized payload is never held twice.
    if data.len() > attachments::MAX_BYTES / 3 * 4 + 4 {
        return Err("invalid: image is larger than 10 MB".into());
    }
    let bytes = STANDARD
        .decode(data.trim())
        .map_err(|e| format!("invalid: data is not base64: {e}"))?;
    let mime = match opt::<String>(a, "mime")? {
        Some(m) => m,
        None => attachments::inspect(&bytes)
            .map_err(|e| ce(&e))?
            .mime
            .to_owned(),
    };
    let alt = opt::<String>(a, "alt")?
        .map(|t| t.replace(['[', ']', '\n'], ""))
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "image".into());
    let comment = match opt::<CommentId>(a, "comment_id")? {
        Some(id) => {
            let all = comments::list(db, issue.id).await.map_err(|e| ce(&e))?;
            let c = all.into_iter().find(|c| c.id == id);
            Some(c.ok_or_else(|| format!("not found: comment {} on {}", id.0, issue.key))?)
        }
        None => None,
    };
    let made = attachments::add(db, &bytes, &mime)
        .await
        .map_err(|e| ce(&e))?;
    let markdown = format!("![{alt}](attachment:{})", made.id.0);
    let join = |text: &str| {
        if text.trim().is_empty() {
            markdown.clone()
        } else {
            format!("{}\n\n{markdown}", text.trim_end())
        }
    };
    if let Some(c) = comment {
        let done = comments::update(db, c.id, &join(&c.body), src(a)).await;
        done.map_err(|e| ce(&e))?;
    } else {
        let patch = IssuePatch {
            description: Some(join(&issue.description)),
            ..IssuePatch::default()
        };
        let done = issues::update(db, issue.id, patch, src(a)).await;
        done.map_err(|e| ce(&e))?;
    }
    Ok(json!({ "attachment_id": made.id.0, "markdown": markdown, "key": issue.key }))
}
