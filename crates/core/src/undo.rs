//! Undo and redo of whole steps (everything one command call changed), in the database only.
//! Sync targets are not told: the next sync sees the reverted values like any other edit.
//!
//! Covered: issue fields, creation (undone by archiving), archive and restore, labels on an issue, custom
//! property values, and every row of the tables in `rows.rs` (restored whole, same id). An entity this module
//! does not know makes the step refuse with an error, so a step is applied whole or not at all.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};
use sqlx::{Row, SqliteConnection};

use crate::{
    ChangeSource, Db, Error, Issue, IssueId, IssuePatch, LabelId, Result, UndoStatus, issues, rows,
};

const ISSUE_FIELDS: &[&str] = &[
    "title",
    "key",
    "archived_at",
    "label",
    "description",
    "status_id",
    "priority",
    "project_id",
    "milestone_id",
    "parent_id",
    "cycle_id",
    "label_ids",
    "start_date",
    "due",
    "estimate_minutes",
    "points",
    "hidden_until",
    "depth",
    "repeat",
    "waiting_on",
    "follow_up",
    "properties",
];

struct Row_ {
    entity: String,
    entity_id: String,
    field: String,
    old: Value,
    new: Value,
}

fn parse(s: Option<String>) -> Result<Value> {
    s.map_or(Ok(Value::Null), |s| {
        serde_json::from_str(&s).map_err(|e| Error::Invalid(e.to_string()))
    })
}

async fn label_of(tx: &mut SqliteConnection, sql: &str) -> Result<Option<String>> {
    Ok(sqlx::query(sql)
        .fetch_optional(tx)
        .await?
        .and_then(|r| r.get::<Option<String>, _>(1)))
}

/// What undo and redo would act on next.
///
/// # Errors
/// Fails when the query fails.
pub async fn undo_status(db: &Db) -> Result<UndoStatus> {
    status(db, None).await
}

/// What undo and redo would act on next among `who`'s own steps.
///
/// # Errors
/// Fails when the query fails.
pub async fn undo_status_for(db: &Db, who: ChangeSource) -> Result<UndoStatus> {
    status(db, Some(who)).await
}

async fn status(db: &Db, who: Option<ChangeSource>) -> Result<UndoStatus> {
    let mut c = db.pool.acquire().await?;
    Ok(UndoStatus {
        undo: label_of(&mut c, &pick_sql(true, Pick::Newest(who))?).await?,
        redo: label_of(&mut c, &pick_sql(false, Pick::Newest(who))?).await?,
    })
}

/// Who else writes, seen from `who`: the owner (the app) and AI (the CLI and agents, one side). System rows
/// (settings, sync) belong to whoever's step they sit in, so a step is `who`'s when none of its rows came from the other side.
fn others_of(who: ChangeSource) -> &'static [ChangeSource] {
    if matches!(who, ChangeSource::Cli | ChangeSource::Agent) {
        &[ChangeSource::Ui]
    } else {
        &[ChangeSource::Cli, ChangeSource::Agent]
    }
}

/// SQL that keeps only `who`'s side's steps (row alias `c`); empty for everyone's.
fn own_filter(who: Option<ChangeSource>) -> Result<String> {
    let Some(who) = who else {
        return Ok(String::new());
    };
    let others = others_of(who)
        .iter()
        .map(|p| serde_json::to_string(p).map(|s| format!("'{s}'")))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| Error::Invalid(e.to_string()))?
        .join(", ");
    Ok(format!(
        " AND NOT EXISTS (SELECT 1 FROM changes o WHERE o.step = c.step AND o.source IN ({others}))"
    ))
}

/// Reverts the newest step that is not undone.
///
/// # Errors
/// `Invalid` when there is nothing to undo or the step is not covered; `Conflict` naming the field when
/// something changed it since. Nothing is applied on error.
pub async fn undo(db: &Db) -> Result<UndoStatus> {
    run(db, true, Pick::Newest(None)).await
}

/// Reapplies the step most recently undone, until a new change is made.
///
/// # Errors
/// As [`undo`].
pub async fn redo(db: &Db) -> Result<UndoStatus> {
    run(db, false, Pick::Newest(None)).await
}

/// [`undo`] over `who`'s own steps only: the owner's undo never takes back what an agent did.
///
/// # Errors
/// As [`undo`].
pub async fn undo_for(db: &Db, who: ChangeSource) -> Result<UndoStatus> {
    run(db, true, Pick::Newest(Some(who))).await
}

/// [`redo`] over `who`'s own steps only.
///
/// # Errors
/// As [`undo`].
pub async fn redo_for(db: &Db, who: ChangeSource) -> Result<UndoStatus> {
    run(db, false, Pick::Newest(Some(who))).await
}

/// Reverts one given step, whoever made it and however old, as undo would. Returns the owner's undo status.
///
/// # Errors
/// `Invalid` when the step does not exist or is already undone; `Conflict` naming the issue when a later step
/// touched or points at what this step wrote; otherwise as [`undo`].
pub async fn revert(db: &Db, step: i64) -> Result<UndoStatus> {
    run(db, true, Pick::Step(step)).await?;
    undo_status_for(db, ChangeSource::Ui).await
}

#[derive(Clone, Copy)]
enum Pick {
    Newest(Option<ChangeSource>),
    Step(i64),
}

/// The query for the step `pick` names, selecting `step, step_label`.
fn pick_sql(undo: bool, pick: Pick) -> Result<String> {
    Ok(match pick {
        Pick::Step(step) => format!(
            "SELECT step, step_label FROM changes WHERE undone = 0 AND step = {step} LIMIT 1"
        ),
        Pick::Newest(who) if undo => format!(
            "SELECT step, step_label FROM changes c WHERE undone = 0 AND step IS NOT NULL{} ORDER BY step DESC LIMIT 1",
            own_filter(who)?
        ),
        Pick::Newest(who) => format!(
            "SELECT step, step_label FROM changes c WHERE undone = 1{} ORDER BY step LIMIT 1",
            own_filter(who)?
        ),
    })
}

async fn rows_of(tx: &mut SqliteConnection, step: i64, undo: bool) -> Result<Vec<Row_>> {
    let order = if undo { "DESC" } else { "ASC" };
    let rows = sqlx::query(&format!(
        "SELECT entity, entity_id, field, old_value, new_value FROM changes WHERE step = ? ORDER BY id {order}"
    ))
    .bind(step)
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(Row_ {
                entity: r.get(0),
                entity_id: r.get(1),
                field: r.get(2),
                old: parse(r.get(3))?,
                new: parse(r.get(4))?,
            })
        })
        .collect()
}

async fn run(db: &Db, undo: bool, pick: Pick) -> Result<UndoStatus> {
    let mut tx = db.pool.begin_with("BEGIN IMMEDIATE").await?;
    let verb = if undo { "undo" } else { "redo" };
    let Some(r) = sqlx::query(&pick_sql(undo, pick)?)
        .fetch_optional(&mut *tx)
        .await?
    else {
        return Err(Error::Invalid(match pick {
            Pick::Step(step) => format!("step {step} is not there or already undone"),
            Pick::Newest(_) => format!("nothing to {verb}"),
        }));
    };
    let step: i64 = r.get(0);
    let label: String = r.get::<Option<String>, _>(1).unwrap_or_default();
    let changes = rows_of(&mut tx, step, undo).await?;
    if let Some(c) = changes.iter().find(|c| !covered(c)) {
        return Err(Error::Invalid(format!(
            "cannot {verb} \"{label}\": changes to {} {} are not covered",
            c.entity, c.field
        )));
    }
    if let Pick::Step(step) = pick {
        later_work(&mut tx, step, &changes).await?;
    }
    let src = if undo {
        ChangeSource::Undo
    } else {
        ChangeSource::Redo
    };
    for c in &changes {
        // Undo goes back to the old value and expects the new one; redo is the reverse.
        let (target, expect) = if undo {
            (&c.old, &c.new)
        } else {
            (&c.new, &c.old)
        };
        apply(&mut tx, src, c, target, expect, undo).await?;
    }
    sqlx::query("UPDATE changes SET undone = ? WHERE step = ?")
        .bind(i64::from(undo))
        .bind(step)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let who = match pick {
        Pick::Newest(who) => who,
        Pick::Step(_) => None,
    };
    status(db, who).await
}

/// A row a change is about: (table, primary key).
type Thing = (String, String);

/// Per table, its foreign keys as (column, table it points at).
type Fks = HashMap<String, Vec<(String, String)>>;

fn key_of(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// The row `c` wrote and, with `refs`, every row it points at (by foreign key, or the label an issue gained or
/// lost): labelling with a label or commenting on an issue is work on that label or issue.
async fn things(
    tx: &mut SqliteConnection,
    c: &Row_,
    refs: bool,
    fks: &mut Fks,
) -> Result<Vec<Thing>> {
    let mut out = Vec::new();
    if let Some(table) = c.entity.strip_prefix(rows::ENTITY_PREFIX) {
        out.push((table.to_owned(), c.entity_id.clone()));
        if refs {
            if !fks.contains_key(table) {
                let list =
                    sqlx::query_as("SELECT \"from\", \"table\" FROM pragma_foreign_key_list(?)")
                        .bind(table)
                        .fetch_all(&mut *tx)
                        .await?;
                fks.insert(table.to_owned(), list);
            }
            for (col, to) in fks.get(table).into_iter().flatten() {
                for row in [&c.old, &c.new] {
                    if let Some(v) = row.get(col).filter(|v| !v.is_null()) {
                        out.push((to.clone(), key_of(v)));
                    }
                }
            }
        }
    } else if c.entity == "issue" {
        out.push(("issues".into(), c.entity_id.clone()));
        if refs && c.field == "label" {
            for v in [&c.old, &c.new].into_iter().filter(|v| !v.is_null()) {
                out.push(("labels".into(), key_of(v)));
            }
        }
    }
    Ok(out)
}

/// Refuses to revert `step` when a later step (not undone) touched or points at a row the step wrote: reverting
/// would take back or hide that later work, for example through a cascading delete or an archive.
async fn later_work(tx: &mut SqliteConnection, step: i64, batch: &[Row_]) -> Result<()> {
    let mut fks = Fks::new();
    let mut mine = HashSet::new();
    for c in batch {
        mine.extend(things(tx, c, false, &mut fks).await?);
    }
    // Undo and redo replays are not work of their own; the rows they replay carry the undone flag.
    let later = sqlx::query(
        "SELECT entity, entity_id, field, old_value, new_value, step_label FROM changes
         WHERE id > (SELECT MAX(id) FROM changes WHERE step = ?1) AND step IS NOT ?1 AND undone = 0
           AND source NOT IN ('\"Undo\"', '\"Redo\"') ORDER BY id",
    )
    .bind(step)
    .fetch_all(&mut *tx)
    .await?;
    for r in later {
        let c = Row_ {
            entity: r.get(0),
            entity_id: r.get(1),
            field: r.get(2),
            old: parse(r.get(3))?,
            new: parse(r.get(4))?,
        };
        let Some((table, key)) = things(tx, &c, true, &mut fks)
            .await?
            .into_iter()
            .find(|t| mine.contains(t))
        else {
            continue;
        };
        let label: Option<String> = r.get(5);
        let issue = if c.entity == "issue" || c.entity == "row:issues" {
            Some(c.entity_id.clone())
        } else {
            [&c.new, &c.old]
                .into_iter()
                .find_map(|row| row.get("issue_id").filter(|v| !v.is_null()).map(key_of))
        };
        let issue_key = match issue.and_then(|id| id.parse().ok()) {
            Some(id) => issues::fetch(tx, IssueId(id)).await.ok().map(|i| i.key),
            None => None,
        };
        let what = issue_key.unwrap_or_else(|| format!("{table} {key}"));
        return Err(Error::Conflict(format!(
            "{what} was changed later by \"{}\"; undo that by hand first, then revert this batch",
            label.unwrap_or_else(|| "another change".into())
        )));
    }
    Ok(())
}

/// Entities whose old descriptive rows ("created", "deleted", "name") sit beside the row snapshots that undo uses.
const DESCRIPTIVE: &[&str] = &[
    "label",
    "label_group",
    "comment",
    "project",
    "milestone",
    "cycle",
    "property_def",
    "status",
    "project_status",
    "view",
    "view_template",
    "view_folder",
    "template",
];

fn covered(c: &Row_) -> bool {
    c.entity.starts_with(rows::ENTITY_PREFIX)
        || DESCRIPTIVE.contains(&c.entity.as_str())
        || (c.entity == "issue" && c.field == "relation")
        || (c.entity == "issue"
            && c.entity_id.parse::<i64>().is_ok()
            && (ISSUE_FIELDS.contains(&c.field.as_str()) || c.field.starts_with("properties.")))
}

fn conflict(key: &str, field: &str) -> Error {
    Error::Conflict(format!("{field} of {key} changed since this step"))
}

async fn apply(
    tx: &mut SqliteConnection,
    src: ChangeSource,
    c: &Row_,
    target: &Value,
    expect: &Value,
    undo: bool,
) -> Result<()> {
    if let Some(table) = c.entity.strip_prefix(rows::ENTITY_PREFIX) {
        return rows::apply(tx, src, table, &c.entity_id, target, expect).await;
    }
    // Descriptive rows and relation edits are reversed through their row snapshots.
    if c.entity != "issue" || c.field == "relation" {
        return Ok(());
    }
    let id = IssueId(
        c.entity_id
            .parse()
            .map_err(|_| Error::Invalid("bad issue id".into()))?,
    );
    let issue = issues::fetch(tx, id).await?;
    let key = issue.key.as_str();
    let field = c.field.as_str();
    match field {
        // A create is recorded as title and key with no old value; only the key row acts.
        "title" if c.old.is_null() => return Ok(()),
        "key" => return issues::set_archived_in(tx, id, src, undo).await,
        "archived_at" => {
            if issue.archived_at.is_some() == expect.is_null() {
                return Err(conflict(key, field));
            }
            return issues::set_archived_in(tx, id, src, !target.is_null()).await;
        }
        _ => {}
    }
    let patch = patch_for(&issue, field, target, expect)?;
    let patch: IssuePatch =
        serde_json::from_value(Value::Object(patch)).map_err(|e| Error::Invalid(e.to_string()))?;
    issues::restore_in(tx, id, patch, src).await?;
    Ok(())
}

/// The patch that moves `field` to `target`, after checking it still holds `expect`.
fn patch_for(
    issue: &Issue,
    field: &str,
    target: &Value,
    expect: &Value,
) -> Result<Map<String, Value>> {
    let key = issue.key.as_str();
    let current = serde_json::to_value(issue).map_err(|e| Error::Invalid(e.to_string()))?;
    let mut patch = Map::new();
    match field {
        "label" => {
            let label = if target.is_null() { expect } else { target };
            let lid = label
                .as_i64()
                .map(LabelId)
                .ok_or_else(|| Error::Invalid("bad label".into()))?;
            let mut ids = issue.label_ids.clone();
            if ids.contains(&lid) == expect.is_null() {
                return Err(conflict(key, field));
            }
            ids.retain(|l| *l != lid);
            if !target.is_null() {
                ids.push(lid);
            }
            patch.insert("label_ids".into(), json!(ids));
        }
        "properties" => {
            if current["properties"] != *expect {
                return Err(conflict(key, field));
            }
            let want = target.as_object().cloned().unwrap_or_default();
            let mut diff: Map<String, Value> = issue
                .properties
                .keys()
                .filter(|k| !want.contains_key(*k))
                .map(|k| (k.clone(), Value::Null))
                .collect();
            diff.extend(want);
            patch.insert("properties".into(), Value::Object(diff));
        }
        _ if field.starts_with("properties.") => {
            let k = &field["properties.".len()..];
            if issue.properties.get(k).unwrap_or(&Value::Null) != expect {
                return Err(conflict(key, field));
            }
            patch.insert("properties".into(), json!({ k: target }));
        }
        _ => {
            if current[field] != *expect {
                return Err(conflict(key, field));
            }
            patch.insert(field.into(), target.clone());
        }
    }
    Ok(patch)
}
