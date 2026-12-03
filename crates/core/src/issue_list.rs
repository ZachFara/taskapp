//! Issues filtered by names, shown with names, most urgent first: `taskapp issue list` and the MCP `list_issues`.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Db, Error, Issue, LabelId, ProjectId, Result, StatusCategory, StatusId, ViewDef, labels,
    projects, references, statuses, views,
};

const PRIORITIES: [&str; 5] = ["None", "Urgent", "High", "Medium", "Low"];

/// Every filter is ids or names; several values in one filter mean any of them.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListQuery {
    pub project: Vec<String>,
    pub status: Vec<String>,
    pub not_status: Vec<String>,
    /// Leaves out every status in the completed or canceled category, whatever it is named.
    pub open: bool,
    /// urgent, high, medium, low, none or 0-4.
    pub priority: Vec<String>,
    /// Issues with any of these labels.
    pub label: Vec<String>,
    pub sort: Option<ListSort>,
    pub limit: Option<usize>,
}

/// Newest first by created or updated time instead of by priority.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListSort {
    Created,
    Updated,
}

fn cond(field: &str, op: &str, ids: &[i64]) -> Value {
    json!({ "Cond": { "field": { "Fixed": field }, "op": op, "value": ids } })
}

fn priority(input: &str) -> Result<i64> {
    PRIORITIES
        .iter()
        .position(|p| p.eq_ignore_ascii_case(input))
        .or_else(|| {
            input
                .parse::<usize>()
                .ok()
                .filter(|n| *n < PRIORITIES.len())
        })
        .and_then(|n| i64::try_from(n).ok())
        .ok_or_else(|| {
            Error::Invalid(format!(
                "priority {input}: use urgent, high, medium, low, none or 0-4"
            ))
        })
}

async fn status_ids(db: &Db, inputs: &[String]) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    for input in inputs {
        ids.extend(references::status(db, Some(input)).await?.map(|s| s.0));
    }
    Ok(ids)
}

async fn filter(db: &Db, q: &ListQuery) -> Result<Value> {
    let mut parts = Vec::new();
    if !q.project.is_empty() {
        let mut ids = Vec::new();
        for input in &q.project {
            ids.extend(references::project(db, Some(input)).await?.map(|p| p.0));
        }
        parts.push(cond("Project", "In", &ids));
    }
    if !q.status.is_empty() {
        parts.push(cond("Status", "In", &status_ids(db, &q.status).await?));
    }
    if !q.not_status.is_empty() {
        parts.push(cond(
            "Status",
            "NotIn",
            &status_ids(db, &q.not_status).await?,
        ));
    }
    if q.open {
        let closed = statuses::list(db).await?.into_iter().filter(|s| {
            matches!(
                s.category,
                StatusCategory::Completed | StatusCategory::Canceled
            )
        });
        let ids: Vec<i64> = closed.map(|s| s.id.0).collect();
        parts.push(cond("Status", "NotIn", &ids));
    }
    if !q.priority.is_empty() {
        let ids = q
            .priority
            .iter()
            .map(|p| priority(p))
            .collect::<Result<Vec<_>>>()?;
        parts.push(cond("Priority", "In", &ids));
    }
    if !q.label.is_empty() {
        let ids = references::labels(db, &q.label).await?;
        parts.push(cond(
            "Label",
            "In",
            &ids.iter().map(|l| l.0).collect::<Vec<_>>(),
        ));
    }
    Ok(if parts.is_empty() {
        Value::Null
    } else {
        json!({ "And": parts })
    })
}

/// Short rows: key, priority, status, project, labels, created, updated, title.
///
/// # Errors
/// `NotFound` for an unknown name, `Invalid` for a bad priority, or a database error.
pub async fn run(db: &Db, q: &ListQuery) -> Result<Value> {
    let def: ViewDef = serde_json::from_value(json!({
        "filter": filter(db, q).await?, "sorts": [], "group_by": null,
        "layout": "List", "columns": [], "include_archived": false,
    }))
    .map_err(|e| Error::Invalid(e.to_string()))?;
    let mut rows = views::query(db, &def).await?;
    let number = |key: &str| key.rsplit('-').next().and_then(|n| n.parse::<u32>().ok());
    match q.sort {
        Some(ListSort::Created) => rows.sort_by_key(|i| std::cmp::Reverse(i.created_at)),
        Some(ListSort::Updated) => rows.sort_by_key(|i| std::cmp::Reverse(i.updated_at)),
        None => rows.sort_by_key(|i| (i.priority == 0, i.priority, number(&i.key))),
    }
    let names = Names::load(db).await?;
    Ok(rows
        .iter()
        .take(q.limit.unwrap_or(usize::MAX))
        .map(|i| {
            json!({
                "key": i.key,
                "priority": priority_name(i.priority),
                "status": names.status(i),
                "project": names.project(i),
                "labels": names.labels(i),
                "created": stamp(i.created_at),
                "updated": stamp(i.updated_at),
                "title": i.title,
            })
        })
        .collect())
}

/// RFC 3339 UTC to the microsecond, the precision the database keeps.
fn stamp(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

#[must_use]
pub fn priority_name(priority: u8) -> &'static str {
    PRIORITIES[usize::from(priority).min(4)]
}

/// Display names for the ids on an issue, so readers need no id lookups.
pub struct Names {
    status: HashMap<StatusId, String>,
    project: HashMap<ProjectId, String>,
    label: HashMap<LabelId, String>,
}

impl Names {
    /// # Errors
    /// Fails on a database error.
    pub async fn load(db: &Db) -> Result<Self> {
        Ok(Self {
            status: statuses::list(db)
                .await?
                .into_iter()
                .map(|s| (s.id, s.name))
                .collect(),
            project: projects::list(db)
                .await?
                .into_iter()
                .map(|p| (p.id, p.name))
                .collect(),
            label: labels::list(db)
                .await?
                .into_iter()
                .map(|l| (l.id, l.name))
                .collect(),
        })
    }

    #[must_use]
    pub fn status(&self, i: &Issue) -> Option<&str> {
        self.status.get(&i.status_id).map(String::as_str)
    }

    #[must_use]
    pub fn project(&self, i: &Issue) -> Option<&str> {
        i.project_id
            .and_then(|p| self.project.get(&p))
            .map(String::as_str)
    }

    #[must_use]
    pub fn labels(&self, i: &Issue) -> Vec<&str> {
        i.label_ids
            .iter()
            .filter_map(|l| self.label.get(l).map(String::as_str))
            .collect()
    }
}
