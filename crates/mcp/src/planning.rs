//! Planning and review: focus, next actions, waiting, stale, shutdown, the day's plan, metrics, forecast, goals,
//! decisions and features. Each read returns what the CLI's `--json` returns.

use serde_json::{Value, json};
use taskapp_core::{
    DecisionInput, DecisionOption, GoalId, decisions, goals, metrics, next_actions, references,
    review, settings, shutdown, stale, waiting,
};

use crate::tools::{Res, Row, Server, arg, ce, ok, opt, src};

pub const TOOLS: &[Row] = &[
    (
        "focus_log",
        "Focus sessions, newest first, with total minutes (`taskapp focus log`). Args (optional): key, range (day, week, month or all).",
        &[],
    ),
    (
        "list_next_actions",
        "Each project's next action and the projects that are stuck without one (`taskapp next`).",
        &[],
    ),
    (
        "list_waiting",
        "Issues waiting on someone or something (`taskapp waiting`).",
        &[],
    ),
    (
        "list_stale",
        "Open issues that have sat too long (`taskapp stale`).",
        &[],
    ),
    (
        "shutdown_state",
        "Where the day's shutdown ritual stands (`taskapp shutdown`).",
        &[],
    ),
    (
        "plan_day",
        "The day's time blocks with planned and done minutes (`taskapp plan`). Args: date (YYYY-MM-DD, default today).",
        &[],
    ),
    (
        "plan_add",
        "Time-block an issue: an event linked to it (`taskapp plan add`). Args: key, at (HH:MM), for (90m, 2h, 1h30m or minutes), date (default today).",
        &["key", "at", "for"],
    ),
    (
        "metrics",
        "Delivery numbers (`taskapp metrics --json`). Args (optional): range (today, week, month, quarter, year or FROM..TO; default week), cycle, project, label, points (true ranks by points).",
        &[],
    ),
    (
        "forecast",
        "When the open issues are likely done (`taskapp forecast --json`). Args (optional): project or cycle.",
        &[],
    ),
    (
        "list_goals",
        "Goals by quarter with linked project ids and progress as [done, total] issues (`taskapp goal list`).",
        &[],
    ),
    (
        "create_goal",
        "Create a quarterly goal. Args: title, quarter (like 2027-Q1), description (optional).",
        &["title", "quarter"],
    ),
    (
        "link_goal",
        "Link a project to a goal (`taskapp goal link`). Args: project (name, slug or id), goal (id).",
        &["project", "goal"],
    ),
    (
        "list_decisions",
        "Decisions, newest first, blocking ones first. Args: status (open, answered, withdrawn or all; default open).",
        &[],
    ),
    ("get_decision", "One decision. Args: id.", &["id"]),
    (
        "raise_decision",
        "Raise a decision for the owner (`taskapp decision create`). Args: question, options (a list of {key, label, tradeoff}), recommend (an option key), mode (blocking or assume; default assume), context (markdown), external_id (unique per source), issues (issue keys).",
        &["question"],
    ),
    (
        "answer_decision",
        "Answer an open decision with exactly one of option (a key) or text. Args: id, option, text, note.",
        &["id"],
    ),
    (
        "list_features",
        "Which optional features are switched on (`taskapp features`).",
        &[],
    ),
];

/// Argument names only these tools read.
pub const ARGS: &[&str] = &[
    "range",
    "at",
    "for",
    "date",
    "cycle",
    "project",
    "label",
    "points",
    "goal",
    "quarter",
    "status",
    "question",
    "options",
    "recommend",
    "mode",
    "context",
    "external_id",
    "issues",
    "option",
    "text",
    "note",
];

pub async fn call(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    let text = |k| opt::<String>(a, k);
    match name {
        "focus_log" => review_out(
            review::focus_log(db, text("key")?.as_deref(), text("range")?.as_deref()).await,
        ),
        "list_next_actions" => ok(&next_actions::list(db).await.map_err(|e| ce(&e))?),
        "list_waiting" => ok(&waiting::list(db).await.map_err(|e| ce(&e))?),
        "list_stale" => ok(&stale::list(db).await.map_err(|e| ce(&e))?),
        "shutdown_state" => {
            let today = metrics::today(db).await.map_err(|e| ce(&e))?;
            ok(&shutdown::state(db, today).await.map_err(|e| ce(&e))?)
        }
        "plan_day" | "plan_add" => {
            let day = match text("date")? {
                Some(d) => review::date(&d).map_err(|e| ce(&e))?,
                None => metrics::today(db).await.map_err(|e| ce(&e))?,
            };
            if name == "plan_day" {
                return review_out(review::plan_day(db, day).await);
            }
            let (key, at, len) = (
                arg::<String>(a, "key")?,
                arg::<String>(a, "at")?,
                arg::<String>(a, "for")?,
            );
            review_out(review::plan_add(db, &key, day, &at, &len, src(a)).await)
        }
        "metrics" | "forecast" | "list_features" => stats_tool(s, name, a).await,
        "list_goals" | "create_goal" | "link_goal" => goal_tool(s, name, a).await,
        _ => decision_tool(s, name, a).await,
    }
}

async fn stats_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    let text = |k| opt::<String>(a, k);
    match name {
        "metrics" => {
            let range = text("range")?.unwrap_or_else(|| "week".into());
            let m = review::metrics_for(
                db,
                &range,
                text("cycle")?.as_deref(),
                text("project")?.as_deref(),
                text("label")?.as_deref(),
                a.get("points") == Some(&Value::Bool(true)),
            )
            .await;
            ok(&m.map_err(|e| ce(&e))?)
        }
        "forecast" => {
            let f = review::forecast_for_names(
                db,
                text("project")?.as_deref(),
                text("cycle")?.as_deref(),
            )
            .await;
            ok(&f.map_err(|e| ce(&e))?)
        }
        _ => {
            let list = settings::features(db).await.map_err(|e| ce(&e))?;
            Ok(json!(
                list.iter()
                    .map(|(name, on)| json!({"name": name, "on": on}))
                    .collect::<Vec<_>>()
            ))
        }
    }
}

fn review_out(r: taskapp_core::Result<Value>) -> Res<Value> {
    r.map_err(|e| ce(&e))
}

async fn goal_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    match name {
        "list_goals" => {
            let mut out = Vec::new();
            for g in goals::list(db).await.map_err(|e| ce(&e))? {
                let mut row = ok(&g)?;
                row["progress"] = json!(goals::progress(db, g.id).await.map_err(|e| ce(&e))?);
                out.push(row);
            }
            Ok(Value::Array(out))
        }
        "create_goal" => {
            let (title, quarter) = (arg::<String>(a, "title")?, arg::<String>(a, "quarter")?);
            ok(
                &goals::create(db, &title, &quarter, opt(a, "description")?, src(a))
                    .await
                    .map_err(|e| ce(&e))?,
            )
        }
        _ => {
            let name = arg::<String>(a, "project")?;
            let project = references::project(db, Some(&name))
                .await
                .map_err(|e| ce(&e))?;
            let project = project.ok_or_else(|| format!("not found: project {name}"))?;
            let goal = GoalId(arg(a, "goal")?);
            goals::link(db, goal, project, src(a))
                .await
                .map_err(|e| ce(&e))?;
            ok(&goals::get(db, goal).await.map_err(|e| ce(&e))?)
        }
    }
}

async fn decision_tool(s: &Server, name: &str, a: &Value) -> Res<Value> {
    let db = &s.db;
    match name {
        "list_decisions" => {
            let status = match opt::<String>(a, "status")?.as_deref() {
                None | Some("open") => Some(taskapp_core::DecisionStatus::Open),
                Some("all") => None,
                Some(other) => Some(serde_json::from_value(json!(other)).map_err(|_| {
                    "invalid: status is open, answered, withdrawn or all".to_owned()
                })?),
            };
            ok(&decisions::list(db, status).await.map_err(|e| ce(&e))?)
        }
        "get_decision" => ok(&decisions::get(db, arg(a, "id")?)
            .await
            .map_err(|e| ce(&e))?),
        "raise_decision" => {
            let mut issue_ids = Vec::new();
            for key in opt::<Vec<String>>(a, "issues")?.unwrap_or_default() {
                let found = taskapp_core::issues::get_by_key(db, &key).await;
                issue_ids.push(found.map_err(|e| ce(&e))?.id);
            }
            let mode = opt(a, "mode")?.unwrap_or(taskapp_core::DecisionMode::Assume);
            let options: Vec<DecisionOption> = opt(a, "options")?.unwrap_or_default();
            let input = DecisionInput {
                question: arg(a, "question")?,
                context: opt(a, "context")?.unwrap_or_default(),
                options,
                recommendation: opt(a, "recommend")?,
                mode,
                source: None,
                external_id: opt(a, "external_id")?,
                issue_ids,
            };
            ok(&decisions::create(db, input, src(a))
                .await
                .map_err(|e| ce(&e))?)
        }
        _ => {
            let note = opt::<String>(a, "note")?.unwrap_or_default();
            let done = decisions::answer(
                db,
                arg(a, "id")?,
                opt(a, "option")?,
                opt(a, "text")?,
                note,
                src(a),
            )
            .await;
            ok(&done.map_err(|e| ce(&e))?)
        }
    }
}
