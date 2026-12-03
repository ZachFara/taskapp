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
    if let Some(rule) = issue
        .repeat
        .as_deref()
        .and_then(|r| r.parse::<taskapp_core::recur::Rule>().ok())
    {
        out["repeat_words"] = json!(rule.words());
    }
    Ok(out)
}
