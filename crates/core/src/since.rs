//! Since you looked: what others (the CLI and agents) changed after the owner's last-seen marker, one entry per
//! step. Opening the page only reads (the very first time it also sets the marker a day back); marking seen moves it.

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Row, sqlite::SqliteRow};

use crate::{ChangeSource, Db, Error, Issue, IssueId, Result, issues, settings};

/// The setting that holds the marker. Written without history: moving it is reading, not editing.
pub const SEEN_KEY: &str = "since_seen";

/// One step by someone else: what it filed, changed and commented on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SinceStep {
    /// `None` for changes made outside any step; those cannot be reverted.
    pub step: Option<i64>,
    pub label: String,
    pub source: ChangeSource,
    /// The AI's name when it gave one, such as "Curia".
    pub agent: Option<String>,
    /// When its newest change happened.
    pub at: DateTime<Utc>,
    pub created: Vec<IssueId>,
    /// Issues it edited but did not create.
    pub changed: Vec<IssueId>,
    /// One entry per comment it added.
    pub commented: Vec<IssueId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SinceReport {
    pub since: DateTime<Utc>,
    /// When the report was made; mark seen up to here so nothing that came in meanwhile is skipped.
    pub until: DateTime<Utc>,
    /// Newest first.
    pub steps: Vec<SinceStep>,
    /// Every issue the steps name, as it is now.
    pub issues: Vec<Issue>,
    pub filed_by_you: u32,
}

/// Others: the people that are not the owner in the app.
const OTHERS: &str = "('\"Cli\"', '\"Agent\"')";

/// The report from the marker. Never marked, the first report sets the marker a day back, so the line stays put
/// instead of rolling with the clock.
///
/// # Errors
/// Fails when a query or the first marker write fails.
pub async fn report(db: &Db) -> Result<SinceReport> {
    let since = if let Some(at) = settings::get::<DateTime<Utc>>(db, SEEN_KEY).await? {
        at
    } else {
        let at = Utc::now() - Duration::days(1);
        mark_seen(db, at).await?;
        at
    };
    report_from(db, since).await
}

/// What others changed after `since` that is not undone.
///
/// # Errors
/// Fails when a query fails or a stored source cannot be read.
pub async fn report_from(db: &Db, since: DateTime<Utc>) -> Result<SinceReport> {
    let until = Utc::now();
    // shortcut: every row since the marker is read at once; page it if a week of agent work gets slow.
    let rows = sqlx::query(&format!(
        "SELECT at, source, entity, entity_id, field, old_value IS NULL, step, step_label,
                json_extract(new_value, '$.issue_id'), agent
         FROM changes WHERE at > ? AND undone = 0 AND source IN {OTHERS} ORDER BY id"
    ))
    .bind(since)
    .fetch_all(&db.pool)
    .await?;
    let mut steps: Vec<SinceStep> = Vec::new();
    for r in &rows {
        add(&mut steps, r);
    }
    steps.reverse();
    let filed_by_you: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM changes WHERE at > ? AND undone = 0 AND source = '\"Ui\"'
           AND entity = 'issue' AND field = 'key' AND old_value IS NULL",
    )
    .bind(since)
    .fetch_one(&db.pool)
    .await?;
    Ok(SinceReport {
        since,
        until,
        issues: issues_of(db, &steps).await?,
        steps,
        filed_by_you: u32::try_from(filed_by_you).unwrap_or(u32::MAX),
    })
}

/// Files one change row under its step: a new comment, a filed issue, or an edit to one.
fn add(steps: &mut Vec<SinceStep>, r: &SqliteRow) {
    let step: Option<i64> = r.get(6);
    // Changes outside a step each stand alone.
    let at = steps
        .iter()
        .position(|s| step.is_some() && s.step == step)
        .unwrap_or_else(|| {
            let source: String = r.get(1);
            steps.push(SinceStep {
                step,
                label: r.get::<Option<String>, _>(7).unwrap_or_default(),
                source: serde_json::from_str(&source).unwrap_or(ChangeSource::Cli),
                agent: r.get(9),
                at: r.get(0),
                created: Vec::new(),
                changed: Vec::new(),
                commented: Vec::new(),
            });
            steps.len() - 1
        });
    let s = &mut steps[at];
    s.at = r.get(0);
    let (entity, entity_id, field, fresh): (String, String, String, bool) =
        (r.get(2), r.get(3), r.get(4), r.get(5));
    match (entity.as_str(), field.as_str()) {
        ("row:comments", "row") if fresh => {
            if let Some(i) = r.get::<Option<i64>, _>(8) {
                s.commented.push(IssueId(i));
            }
        }
        ("issue", f) => {
            let Ok(i) = entity_id.parse().map(IssueId) else {
                return;
            };
            // A create also records the title with no old value; that is part of filing, not an edit.
            let part_of_create = f == "title" && fresh;
            if f == "key" && fresh {
                s.created.push(i);
                s.changed.retain(|c| *c != i);
            } else if !(part_of_create || s.created.contains(&i) || s.changed.contains(&i)) {
                s.changed.push(i);
            }
        }
        _ => {}
    }
}

/// Every issue the steps name, as it is now; one deleted since is left out.
async fn issues_of(db: &Db, steps: &[SinceStep]) -> Result<Vec<Issue>> {
    let ids: BTreeSet<i64> = steps
        .iter()
        .flat_map(|s| s.created.iter().chain(&s.changed).chain(&s.commented))
        .map(|i| i.0)
        .collect();
    let mut found = Vec::with_capacity(ids.len());
    for id in ids {
        match issues::get(db, IssueId(id)).await {
            Ok(i) => found.push(i),
            Err(Error::NotFound(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(found)
}

/// Moves the marker to `at` (never past now).
///
/// # Errors
/// Fails when the write fails.
pub async fn mark_seen(db: &Db, at: DateTime<Utc>) -> Result<()> {
    let value =
        serde_json::to_string(&at.min(Utc::now())).map_err(|e| Error::Invalid(e.to_string()))?;
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(SEEN_KEY)
    .bind(value)
    .execute(&db.pool)
    .await?;
    Ok(())
}
