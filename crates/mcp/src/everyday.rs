//! The CLI's everyday and GTD actions: defer, wait, repeat, links, delete, move, the Inbox, next actions, labels and
//! groups, status and cycle settings, comments, pins and the archive. Names in, the CLI's `--json` out.

use chrono::NaiveDate;
use serde_json::{Value, json};
use taskapp_core::{
    FlowKind, InboxChoice, IssuePatch, LinkKind, PinKind, ProjectId, comments, cycles, delete,
    inbox, issues, label_groups, labels, links, metrics, next_actions, pins, project_statuses,
    projects, references, statuses, tickler, views,
};

use crate::tools::{Res, Row, Server, arg, ce, ok, opt, src};

const fn t(name: &'static str, desc: &'static str, req: &'static [&'static str]) -> Row {
    (name, desc, req)
}

pub const TOOLS: &[Row] = &[
    t(
        "defer_issue",
        "Hide an issue until a later day (`taskapp issue defer`). Args: key, until (YYYY-MM-DD) or clear (true brings it back).",
        &["key"],
    ),
    t(
        "wait_issue",
        "Note who an issue waits on and a follow-up day (`taskapp issue wait`). Args: key, on, until (YYYY-MM-DD), clear (true clears both).",
        &["key"],
    ),
    t(
        "repeat_issue",
        "Set an issue's repeat rule, clear it, or skip to the next occurrence (`taskapp issue repeat`). Args: key, rule, clear, skip.",
        &["key"],
    ),
    t(
        "link_issue",
        "Attach a web link to an issue (`taskapp issue link`). Args: key, url, title (optional), kind (solution, reference, pr, commit, doc or other; default other).",
        &["key", "url"],
    ),
    t("list_links", "An issue's web links. Args: key.", &["key"]),
    t(
        "delete_issue",
        "Delete an issue for good (`taskapp issue delete`); takes a database snapshot first and is one undo step. Args: key, yes (must be true).",
        &["key", "yes"],
    ),
    t(
        "move_issue",
        "Move an issue to a project (`taskapp issue update --project`). Args: key, project (name, slug or id).",
        &["key", "project"],
    ),
    t(
        "list_inbox",
        "The next Inbox items, oldest first, with the total (`taskapp inbox`). Args: limit (default 5).",
        &[],
    ),
    t(
        "process_inbox",
        "Clear one Inbox issue with exactly one choice (`taskapp inbox process`). Args: key plus one of do (true), delegate (note), defer (YYYY-MM-DD), next (project), someday (true), schedule (YYYY-MM-DD, with optional at HH:MM), backlog (true, with optional project), trash (true); next may add as_next_action.",
        &["key"],
    ),
    t(
        "set_next_action",
        "Flag the issue that is a project's next action, or clear it (`taskapp project next`). Args: project, target (issue key, or clear). Returns every project's next action.",
        &["project", "target"],
    ),
    t(
        "create_project_status",
        "Create a project status (`taskapp project status-create`). Args: name, category, color.",
        &["name", "category", "color"],
    ),
    t(
        "label_add",
        "Put a label on an issue (`taskapp label add`). Args: key, label.",
        &["key", "label"],
    ),
    t(
        "label_remove",
        "Take a label off an issue. Args: key, label.",
        &["key", "label"],
    ),
    t("list_label_groups", "List label groups.", &[]),
    t(
        "create_label_group",
        "Create a label group (`taskapp label group create`). Args: name, exclusive (true allows one label of the group per issue).",
        &["name"],
    ),
    t(
        "label_group_add",
        "Put a label in a group. Args: group, label.",
        &["group", "label"],
    ),
    t(
        "label_group_remove",
        "Take a label out of its group. Args: label.",
        &["label"],
    ),
    t(
        "label_group_exclusive",
        "Make a group exclusive or not. Args: group, exclusive.",
        &["group", "exclusive"],
    ),
    t(
        "delete_label_group",
        "Delete a label group; its labels stay. Args: group.",
        &["group"],
    ),
    t(
        "update_status",
        "Set a status's definition, flow kind and nudge (`taskapp status update`). Args: name, definition, kind (active, waiting or idle), nudge_days (0 clears).",
        &["name"],
    ),
    t(
        "set_cycle",
        "Write a cycle's retrospective (`taskapp cycle set`). Args: cycle (name or id), goal, goal_met (yes or no), rating (1 to 5), notes.",
        &["cycle"],
    ),
    t(
        "list_comments",
        "An issue's comments, oldest first, each with author (You, AI, Imported) and agent name (`taskapp comment list`). Args: key.",
        &["key"],
    ),
    t(
        "edit_comment",
        "Change a comment's text. Args: comment_id, body.",
        &["comment_id", "body"],
    ),
    t(
        "pin",
        "Pin something. Args: kind (Issue, Project, View, Cycle, Note, Url, Folder), target (an issue key, project or cycle name, or the target text), title (optional).",
        &["kind", "target"],
    ),
    t(
        "unpin",
        "Remove a pin. Args: id, or kind and target as for pin.",
        &[],
    ),
    t(
        "list_archive",
        "Archived issues, newest first (`taskapp archive list`).",
        &[],
    ),
];

/// Argument names only these tools read.
pub const ARGS: &[&str] = &[
    "until",
    "clear",
    "on",
    "rule",
    "skip",
    "url",
    "yes",
    "do",
    "delegate",
    "defer",
    "next",
    "someday",
    "schedule",
    "at",
    "backlog",
    "as_next_action",
    "trash",
    "project",
    "label",
    "group",
    "exclusive",
    "definition",
    "nudge_days",
    "cycle",
    "goal",
    "goal_met",
    "rating",
    "comment_id",
    "limit",
];

fn date(a: &Value, k: &str) -> Res<Option<NaiveDate>> {
    opt(a, k)
}

fn flag(a: &Value, k: &str) -> bool {
    a.get(k) == Some(&Value::Bool(true))
}

fn name_of<T>(found: Option<T>, what: &str, name: &str) -> Res<T> {
    found.ok_or_else(|| format!("not found: {what} {name}"))
}

/// A label by name (any case), as the CLI finds it.
async fn label_id(s: &Server, a: &Value, k: &str) -> Res<taskapp_core::LabelId> {
    let found = references::labels(&s.db, &[arg::<String>(a, k)?]).await;
    name_of(found.map_err(|e| ce(&e))?.first().copied(), "label", k)
}

async fn group_id(s: &Server, a: &Value) -> Res<taskapp_core::LabelGroupId> {
    let name = arg::<String>(a, "group")?;
    let all = label_groups::list(&s.db).await.map_err(|e| ce(&e))?;
    let g = all.into_iter().find(|g| g.name.eq_ignore_ascii_case(&name));
    Ok(name_of(g, "label group", &name)?.id)
}

async fn project_id(s: &Server, a: &Value, k: &str) -> Res<ProjectId> {
    let name = arg::<String>(a, k)?;
    let found = references::project(&s.db, Some(&name)).await;
    name_of(found.map_err(|e| ce(&e))?, "project", &name)
}

/// A pin's target as stored: an issue key, a project's slug or a cycle's number; a name is turned into that.
async fn pin_target(s: &Server, kind: PinKind, a: &Value) -> Res<String> {
    let (db, target) = (&s.db, arg::<String>(a, "target")?);
    let found = match kind {
        PinKind::Issue => issues::get_by_key(db, &target).await.map(|i| Some(i.key)),
        PinKind::Project => match references::project(db, Some(&target)).await {
            Ok(Some(id)) => projects::list(db)
                .await
                .map(|all| all.into_iter().find(|p| p.id == id).map(|p| p.slug)),
            other => other.map(|_| None),
        },
        PinKind::Cycle => match references::cycle(db, Some(&target)).await {
            Ok(Some(id)) => cycles::list(db).await.map(|all| {
                all.into_iter()
                    .find(|c| c.id == id)
                    .map(|c| c.number.to_string())
            }),
            other => other.map(|_| None),
        },
        _ => return Ok(target),
    };
    name_of(found.map_err(|e| ce(&e))?, "pin target", &target)
}

pub async fn call(s: &Server, name: &str, a: &Value) -> Res<Value> {
    match name {
        "defer_issue" | "wait_issue" | "repeat_issue" | "move_issue" => {
            issue_state(s, name, a).await
        }
        "link_issue" | "list_links" | "delete_issue" | "list_comments" | "edit_comment" => {
            issue_extras(s, name, a).await
        }
        "list_inbox" | "process_inbox" => inbox_tool(s, name, a).await,
        "label_add"
        | "label_remove"
        | "list_label_groups"
        | "create_label_group"
        | "label_group_add"
        | "label_group_remove"
        | "label_group_exclusive"
        | "delete_label_group" => label_tool(s, name, a).await,
        _ => setting_tool(s, name, a).await,
    }
}

async fn issue_state(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    let issue = s.issue_by_key(a, "key").await?;
    let patch = match name {
        "defer_issue" => {
            let until = match (date(a, "until")?, flag(a, "clear")) {
                (Some(d), false) => Some(d),
                (None, true) => None,
                _ => return Err("invalid: give until (a date) or clear".into()),
            };
            let today = metrics::today(db).await.map_err(|e| ce(&e))?;
            return ok(&tickler::defer(db, issue.id, until, today, src(a))
                .await
                .map_err(|e| ce(&e))?);
        }
        "wait_issue" => {
            let (on, until) = (opt::<String>(a, "on")?, date(a, "until")?);
            if on.is_none() && until.is_none() && !flag(a, "clear") {
                return Err("invalid: give on, until or clear".into());
            }
            if flag(a, "clear") {
                IssuePatch {
                    waiting_on: Some(None),
                    follow_up: Some(None),
                    ..IssuePatch::default()
                }
            } else {
                IssuePatch {
                    waiting_on: on.map(|n| Some(n.trim().to_owned())),
                    follow_up: until.map(Some),
                    ..IssuePatch::default()
                }
            }
        }
        "repeat_issue" => {
            if flag(a, "skip") {
                let done = issues::skip_repeat(db, issue.id, src(a)).await;
                return ok(&done.map_err(|e| ce(&e))?);
            }
            let rule = opt::<String>(a, "rule")?;
            if rule.is_none() && !flag(a, "clear") {
                return Err("invalid: give a rule, clear or skip".into());
            }
            IssuePatch {
                repeat: Some(rule),
                ..IssuePatch::default()
            }
        }
        _ => {
            let id = project_id(s, a, "project").await?;
            IssuePatch {
                project_id: Some(Some(id)),
                ..IssuePatch::default()
            }
        }
    };
    ok(&issues::update(db, issue.id, patch, src(a))
        .await
        .map_err(|e| ce(&e))?)
}

async fn issue_extras(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    if name == "edit_comment" {
        let body = arg::<String>(a, "body")?;
        let done = comments::update(db, arg(a, "comment_id")?, &body, src(a)).await;
        return ok(&done.map_err(|e| ce(&e))?);
    }
    let issue = s.issue_by_key(a, "key").await?;
    match name {
        "link_issue" => {
            let kind: Option<LinkKind> = opt(a, "kind")?;
            let done = links::add(
                db,
                issue.id,
                &arg::<String>(a, "url")?,
                opt(a, "title")?,
                kind,
                src(a),
            )
            .await;
            ok(&done.map_err(|e| ce(&e))?)
        }
        "list_links" => ok(&links::list(db, issue.id).await.map_err(|e| ce(&e))?),
        "list_comments" => ok(&comments::list_with_authors(db, issue.id)
            .await
            .map_err(|e| ce(&e))?),
        _ => {
            if !flag(a, "yes") {
                return Err(format!(
                    "invalid: delete_issue removes {} for good; call undo right after to restore it. Pass yes: true",
                    issue.key
                ));
            }
            s.snapshot("delete-issues").await?;
            delete::remove(db, &[issue.id], src(a))
                .await
                .map_err(|e| ce(&e))?;
            Ok(json!({ "deleted": issue.key }))
        }
    }
}

async fn inbox_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    let today = metrics::today(db).await.map_err(|e| ce(&e))?;
    if name == "list_inbox" {
        let all = inbox::list(db, today).await.map_err(|e| ce(&e))?;
        let n = opt::<usize>(a, "limit")?.unwrap_or(5);
        return Ok(json!({ "total": all.len(), "items": all.iter().take(n).collect::<Vec<_>>() }));
    }
    let project = |k: &'static str| async move {
        references::project(db, opt::<String>(a, k)?.as_deref())
            .await
            .map_err(|e| ce(&e))
    };
    let choice = if flag(a, "do") {
        InboxChoice::Done
    } else if let Some(note) = opt::<String>(a, "delegate")? {
        InboxChoice::Delegate { note }
    } else if let Some(until) = date(a, "defer")? {
        InboxChoice::Defer { until }
    } else if a.get("next").is_some_and(|v| !v.is_null()) {
        InboxChoice::Next {
            project: project("next").await?,
            as_next_action: flag(a, "as_next_action"),
        }
    } else if flag(a, "someday") {
        InboxChoice::Someday
    } else if let Some(date) = date(a, "schedule")? {
        InboxChoice::Schedule {
            date,
            time: opt(a, "at")?,
        }
    } else if flag(a, "backlog") {
        InboxChoice::Backlog {
            project: project("project").await?,
        }
    } else if flag(a, "trash") {
        InboxChoice::Trash
    } else {
        return Err("invalid: pass exactly one of do, delegate, defer, next, someday, schedule, backlog, trash".into());
    };
    let issue = s.issue_by_key(a, "key").await?;
    ok(&inbox::process(db, issue.id, choice, today, src(a))
        .await
        .map_err(|e| ce(&e))?)
}

async fn label_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let (db, c) = (&s.db, src(a));
    match name {
        "label_add" | "label_remove" => {
            let issue = s.issue_by_key(a, "key").await?;
            let label = label_id(s, a, "label").await?;
            let done = if name == "label_add" {
                labels::add_label(db, issue.id, label, c).await
            } else {
                labels::remove_label(db, issue.id, label, c).await
            };
            done.map_err(|e| ce(&e))?;
            ok(&issues::get(db, issue.id).await.map_err(|e| ce(&e))?)
        }
        _ => group_tool(s, name, a).await,
    }
}

async fn group_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let (db, c) = (&s.db, src(a));
    match name {
        "list_label_groups" => ok(&label_groups::list(db).await.map_err(|e| ce(&e))?),
        "create_label_group" => {
            let made = label_groups::create(db, &arg::<String>(a, "name")?, c).await;
            let g = made.map_err(|e| ce(&e))?;
            if !flag(a, "exclusive") {
                return ok(&g);
            }
            ok(&label_groups::set_exclusive(db, g.id, true, c)
                .await
                .map_err(|e| ce(&e))?)
        }
        "label_group_add" | "label_group_remove" => {
            let group = if name == "label_group_add" {
                Some(group_id(s, a).await?)
            } else {
                None
            };
            let label = arg::<String>(a, "label")?;
            let all = labels::list(db).await.map_err(|e| ce(&e))?;
            let mut l = name_of(
                all.into_iter()
                    .find(|l| l.name.eq_ignore_ascii_case(&label)),
                "label",
                &label,
            )?;
            l.group_id = group;
            ok(&labels::update(db, l, c).await.map_err(|e| ce(&e))?)
        }
        "label_group_exclusive" => {
            let on = arg::<bool>(a, "exclusive")?;
            let done = label_groups::set_exclusive(db, group_id(s, a).await?, on, c).await;
            ok(&done.map_err(|e| ce(&e))?)
        }
        _ => {
            label_groups::delete(db, group_id(s, a).await?, c)
                .await
                .map_err(|e| ce(&e))?;
            Ok(json!({ "deleted": arg::<String>(a, "group")? }))
        }
    }
}

async fn setting_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let (db, c) = (&s.db, src(a));
    match name {
        "set_next_action" => {
            let project = project_id(s, a, "project").await?;
            let target = arg::<String>(a, "target")?;
            let issue = if target == "clear" {
                None
            } else {
                Some(s.issue_by_key(a, "target").await?.id)
            };
            next_actions::set(db, project, issue, c)
                .await
                .map_err(|e| ce(&e))?;
            ok(&next_actions::list(db).await.map_err(|e| ce(&e))?)
        }
        "create_project_status" => {
            let (n, color) = (arg::<String>(a, "name")?, arg::<String>(a, "color")?);
            let made = project_statuses::create(db, &n, arg(a, "category")?, &color, None, c).await;
            ok(&made.map_err(|e| ce(&e))?)
        }
        "update_status" => update_status(s, a).await,
        "set_cycle" => set_cycle(s, a).await,
        "pin" | "unpin" => pin_tool(s, name, a).await,
        _ => ok(&archived(s).await?),
    }
}

async fn update_status(s: &Server, a: &Value) -> Res<Value> {
    let db = &s.db;
    let n = arg::<String>(a, "name")?;
    let id = name_of(
        references::status(db, Some(&n)).await.map_err(|e| ce(&e))?,
        "status",
        &n,
    )?;
    let kind = match opt::<String>(a, "kind")?
        .map(|k| k.to_lowercase())
        .as_deref()
    {
        None => None,
        Some("active") => Some(FlowKind::Active),
        Some("waiting") => Some(FlowKind::Waiting),
        Some("idle") => Some(FlowKind::Idle),
        Some(_) => return Err("invalid: kind is active, waiting or idle".into()),
    };
    let done = statuses::set_flow(
        db,
        id,
        opt(a, "definition")?,
        kind,
        opt(a, "nudge_days")?,
        src(a),
    )
    .await;
    ok(&done.map_err(|e| ce(&e))?)
}

async fn pin_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let (db, c) = (&s.db, src(a));
    if name == "pin" {
        let kind = arg::<PinKind>(a, "kind")?;
        let target = pin_target(s, kind, a).await?;
        return ok(&pins::pin_as(db, c, kind, &target, opt(a, "title")?)
            .await
            .map_err(|e| ce(&e))?);
    }
    let id = if let Some(id) = opt(a, "id")? {
        id
    } else {
        let kind = arg::<PinKind>(a, "kind")?;
        let target = pin_target(s, kind, a).await?;
        let all = pins::list_resolved(db).await.map_err(|e| ce(&e))?;
        let found = all
            .into_iter()
            .find(|p| p.pin.kind == kind && p.pin.target == target);
        name_of(found, "pin", &target)?.pin.id
    };
    pins::unpin_as(db, c, id).await.map_err(|e| ce(&e))?;
    Ok(json!({ "ok": true }))
}

async fn set_cycle(s: &Server, a: &Value) -> Res<Value> {
    let db = &s.db;
    let name = arg::<String>(a, "cycle")?;
    let id = name_of(
        references::cycle(db, Some(&name))
            .await
            .map_err(|e| ce(&e))?,
        "cycle",
        &name,
    )?;
    let all = cycles::list(db).await.map_err(|e| ce(&e))?;
    let mut c = name_of(all.into_iter().find(|c| c.id == id), "cycle", &name)?;
    c.goal = opt(a, "goal")?.or(c.goal);
    c.rating = opt(a, "rating")?.or(c.rating);
    c.notes = opt(a, "notes")?.unwrap_or(c.notes);
    c.goal_met = match opt::<String>(a, "goal_met")?.as_deref() {
        None => c.goal_met,
        Some("yes") => Some(true),
        Some("no") => Some(false),
        Some(_) => return Err("invalid: goal_met is yes or no".into()),
    };
    ok(&cycles::update(db, c, src(a)).await.map_err(|e| ce(&e))?)
}

/// As `taskapp archive list`.
async fn archived(s: &Server) -> Res<Vec<Value>> {
    let def = serde_json::from_value(json!({
        "filter": {"Cond": {"field": {"Fixed": "Archived"}, "op": "Eq", "value": true}},
        "sorts": [], "group_by": null, "layout": "List", "columns": [], "include_archived": true,
    }))
    .map_err(|e| e.to_string())?;
    let mut rows = views::query(&s.db, &def).await.map_err(|e| ce(&e))?;
    rows.sort_by_key(|i| std::cmp::Reverse(i.archived_at));
    Ok(rows
        .iter()
        .map(|i| json!({"key": i.key, "title": i.title, "archived_at": i.archived_at}))
        .collect())
}
