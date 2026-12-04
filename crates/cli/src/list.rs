//! `taskapp issue list`: issues filtered by names, shown with names, most urgent first.

use serde_json::{Value, json};
use taskapp_core::{
    Db, Error, Issue, Result, issue_list,
    issue_list::{ListQuery, ListSort, Names, priority_name},
    issues,
};

#[derive(clap::Args)]
pub struct ListArgs {
    /// Project id, slug or name; repeat or separate with commas.
    #[arg(long, value_delimiter = ',')]
    project: Vec<String>,
    /// Only these statuses (id or name); repeat or separate with commas.
    #[arg(long, value_delimiter = ',')]
    status: Vec<String>,
    /// Leave out these statuses, such as Done,Canceled,Someday.
    #[arg(long, value_delimiter = ',')]
    not_status: Vec<String>,
    /// Leave out every status in the completed or canceled category, whatever it is named.
    #[arg(long)]
    open: bool,
    /// urgent, high, medium, low, none or 0-4; repeat or separate with commas.
    #[arg(long, value_delimiter = ',')]
    priority: Vec<String>,
    /// Label name; issues with any of the given labels.
    #[arg(long, value_delimiter = ',')]
    label: Vec<String>,
    /// Newest first by created or updated time instead of by priority.
    #[arg(long, value_enum)]
    sort: Option<SortBy>,
    /// Show at most this many issues.
    #[arg(long)]
    limit: Option<usize>,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum SortBy {
    Created,
    Updated,
}

pub async fn run(db: &Db, args: ListArgs) -> Result<Value> {
    let q = ListQuery {
        project: args.project,
        status: args.status,
        not_status: args.not_status,
        open: args.open,
        priority: args.priority,
        label: args.label,
        sort: args.sort.map(|s| match s {
            SortBy::Created => ListSort::Created,
            SortBy::Updated => ListSort::Updated,
        }),
        limit: args.limit,
    };
    issue_list::run(db, &q).await
}

/// `issue search` table: key, status, project and title, as `issue list` names them. Without `table`
/// (`--json`) the full objects stay.
pub async fn search_view(db: &Db, found: Value, table: bool) -> Result<Value> {
    if !table {
        return Ok(found);
    }
    let found: Vec<Issue> =
        serde_json::from_value(found).map_err(|e| Error::Invalid(e.to_string()))?;
    let names = Names::load(db).await?;
    Ok(found
        .iter()
        .map(|i| {
            json!({
                "key": i.key,
                "status": names.status(i),
                "project": names.project(i),
                "title": i.title,
            })
        })
        .collect())
}

/// `comment list` table: who, local time in the workspace zone, text. `--json` keeps the full rows.
pub async fn comment_table(db: &Db, rows: Value, table: bool) -> Result<Value> {
    if !table {
        return Ok(rows);
    }
    let tz: String = taskapp_core::settings::get(db, "timezone")
        .await?
        .unwrap_or_else(|| "UTC".into());
    let zone: chrono_tz::Tz = tz
        .parse()
        .map_err(|_| Error::Invalid(format!("unknown time zone {tz}")))?;
    let at = |r: &Value| {
        r["created_at"]
            .as_str()
            .and_then(|t| t.parse::<chrono::DateTime<chrono::Utc>>().ok())
            .map(|t| t.with_timezone(&zone).format("%Y-%m-%d %H:%M").to_string())
    };
    Ok(rows
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let who = r["agent"]
                .as_str()
                .unwrap_or_else(|| r["author"].as_str().unwrap_or(""));
            json!({ "who": who, "when": at(r), "comment": r["body"] })
        })
        .collect())
}

/// `issue get`: the raw issue plus names; ids and numeric priority stay.
pub async fn get(db: &Db, key: &str) -> Result<Value> {
    let issue = issues::get_by_key(db, key).await?;
    let names = Names::load(db).await?;
    let mut out = serde_json::to_value(&issue).map_err(|e| Error::Invalid(e.to_string()))?;
    out["status"] = json!(names.status(&issue));
    out["project"] = json!(names.project(&issue));
    out["labels"] = json!(names.labels(&issue));
    out["priority_name"] = json!(priority_name(issue.priority));
    let (done, total) = taskapp_core::checklist::counts(&issue.description);
    out["checklist"] = json!({ "done": done, "total": total });
    out["comments"] = json!(taskapp_core::comments::list(db, issue.id).await?.len());
    if let Some(rule) = issue
        .repeat
        .as_deref()
        .and_then(|r| r.parse::<taskapp_core::recur::Rule>().ok())
    {
        out["repeat_words"] = json!(rule.words());
    }
    Ok(out)
}
