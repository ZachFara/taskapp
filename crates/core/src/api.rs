//! JSON access to the same core operations used by the app: one dispatch table for `taskapp api` and the MCP server.

use std::{future::Future, path::Path};

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
// The command table names `taskapp_core::palette` as seen from other crates.
use crate as taskapp_core;
use crate::{
    Applied, AppliedTemplate, Attachment, AttachmentData, AttachmentId, Bar, BulkPatch, Change,
    ChangeSource, Comment, CommentId, Cycle, CycleId, Db, Decision, DecisionId, DecisionInput,
    DecisionStatus, Error, Event, EventId, EventInput, FlowKind, FocusSession, FolderSection,
    Forecast, ForecastQuery, Goal, GoalId, ImportPlan, InboxChoice, Issue, IssueId, IssuePatch,
    IssueStats, IssueTemplate, Label, LabelGroup, LabelGroupId, LabelId, Link, LinkId, LinkKind,
    Measure, Metrics, MetricsQuery, Milestone, MilestoneId, NewIssue, NextAction, ParsedQuickAdd,
    Pin, PinId, PinKind, Placement, ProgressScope, ProgressSeries, Project, ProjectId, ProjectRow,
    ProjectStatus, ProjectStatusCategory, ProjectStatusId, PropertyAppliesTo, PropertyDef,
    PropertyKind, Relation, RelationKind, RelationKindDef, Reschedule, ResolvedPin, Result,
    SavedView, SelectOption, ShutdownState, StaleIssue, Status, StatusCategory, StatusId,
    SyncState, SyncStatus, TemplateId, TemplateInput, UndoStatus, VelocityPeriod, ViewDef,
    ViewEntity, ViewFolder, ViewFolderId, ViewId, ViewTemplate, ViewTemplateId, WorkBlock,
    WorkBlockId, WorkspaceStatus, attachments, backup, blocks, bulk, comments, cycles, decisions,
    delete, events, focus, forecast, goals, history, import, inbox, insights, issues, label_groups,
    labels, links, metrics, next_actions, pins, project_statuses, projects, properties, quickadd,
    relation_kinds, relations, schedule, search, settings, shutdown, stale, statuses, templates,
    tickler, undo, view_folders, view_templates, views, waiting, workspace,
};

// Lets the CLI and the MCP server share one table while each records its own change source.
tokio::task_local! { static SOURCE: ChangeSource; }

fn source() -> ChangeSource {
    SOURCE.get()
}

struct State<'a> {
    db: &'a Db,
    tz: String,
    backup_dir: &'a Path,
}

fn today(s: &State<'_>) -> Result<NaiveDate> {
    let tz: chrono_tz::Tz =
        s.tz.parse()
            .map_err(|_| Error::Invalid(format!("unknown time zone {}", s.tz)))?;
    Ok(Utc::now().with_timezone(&tz).date_naive())
}

fn all_issues_def() -> ViewDef {
    ViewDef {
        include_archived: true,
        ..ViewDef::default()
    }
}

type Handler = for<'a> fn(
    &'a State<'a>,
    Value,
) -> std::pin::Pin<Box<dyn Future<Output = Result<Value>> + Send + 'a>>;

struct Operation {
    name: &'static str,
    args: &'static [(&'static str, &'static str)],
    result: &'static str,
    handler: Handler,
}

macro_rules! define_api {
    ($($name:ident($s:ident $(, $a:ident : $t:ty)*) -> $r:ty $body:block)*) => {
        const OPERATIONS: &[Operation] = &[$(Operation {
            name: stringify!($name),
            args: &[$((stringify!($a), stringify!($t))),*],
            result: stringify!($r),
            handler: |$s, args| Box::pin(async move {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Args { $($a: $t),* }
                let large_bulk = stringify!($name) == "issues_bulk_update"
                    && args.get("ids").and_then(Value::as_array).is_some_and(|ids| ids.len() > 10);
                let Args { $($a),* } = serde_json::from_value(args)
                    .map_err(|e| Error::Invalid(e.to_string()))?;
                match stringify!($name) {
                    "properties_delete_def" => snapshot($s.db, $s.backup_dir, "delete-property").await?,
                    "properties_change_kind" => snapshot($s.db, $s.backup_dir, "change-kind").await?,
                    "issues_delete" | "issues_empty_archive" => snapshot($s.db, $s.backup_dir, "delete-issues").await?,
                    "issues_bulk_update" if large_bulk => snapshot($s.db, $s.backup_dir, "bulk-update").await?,
                    _ => {}
                }
                let out: Result<$r> = (async move $body).await;
                serde_json::to_value(out?).map_err(|e| Error::Invalid(e.to_string()))
            }),
        }),*];
    };
}

async fn snapshot(db: &Db, dir: &Path, reason: &str) -> Result<()> {
    backup::snapshot(db, dir, reason).await.map(|_| ())
}

crate::with_commands!(define_api, source());

#[must_use]
pub fn names() -> Value {
    json!(OPERATIONS.iter().map(|op| op.name).collect::<Vec<_>>())
}

/// # Errors
/// `NotFound` for an unknown name.
pub fn describe(name: &str) -> Result<Value> {
    let op = operation(name)?;
    Ok(json!({
        "name": op.name,
        "arguments": op.args.iter().map(|(name, ty)| json!({"name": name, "type": ty})).collect::<Vec<_>>(),
        "result": op.result,
    }))
}

fn operation(name: &str) -> Result<&'static Operation> {
    OPERATIONS
        .iter()
        .find(|op| op.name == name)
        .ok_or_else(|| Error::NotFound(format!("command {name}")))
}

/// The table serves AI (the CLI and agents): the owner's Since-you-looked marker is refused, deletes need
/// `"yes": true` like the friendly tools, and backups go only to the usual backup directory.
fn guard(name: &str, args: &mut serde_json::Map<String, Value>, backup_dir: &Path) -> Result<()> {
    if name == "history_mark_seen" {
        return Err(Error::Invalid(
            "history_mark_seen moves the owner's Since you looked marker; only the owner marks it, in the app".into(),
        ));
    }
    if (name.contains("delete") || name == "issues_empty_archive")
        && args.remove("yes") != Some(Value::Bool(true))
    {
        return Err(Error::Invalid(format!(
            "{name} deletes; add \"yes\": true to the arguments to confirm"
        )));
    }
    if name.starts_with("backup_") {
        match args.get("dir").and_then(Value::as_str) {
            None => {
                args.insert("dir".into(), json!(backup_dir.to_string_lossy()));
            }
            Some(dir) if Path::new(dir) == backup_dir => {}
            Some(dir) => {
                return Err(Error::Invalid(format!(
                    "backups go only to {}; leave out dir (got {dir})",
                    backup_dir.display()
                )));
            }
        }
    }
    Ok(())
}

/// Runs one operation; its changes record `source`.
///
/// # Errors
/// `NotFound` for an unknown name, `Invalid` for bad arguments, else whatever the operation returns.
pub async fn call(
    db: &Db,
    backup_dir: &Path,
    source: ChangeSource,
    name: &str,
    args: Value,
) -> Result<Value> {
    let op = operation(name)?;
    let Value::Object(mut args) = args else {
        return Err(Error::Invalid("arguments must be a JSON object".into()));
    };
    guard(name, &mut args, backup_dir)?;
    let args = Value::Object(args);
    let state = State {
        db,
        backup_dir,
        // The owner's zone, whatever the shell or agent says: "today" must match the app's.
        tz: match settings::get::<String>(db, "timezone").await? {
            Some(tz) => tz,
            None => workspace::system_tz(),
        },
    };
    SOURCE.scope(source, (op.handler)(&state, args)).await
}
