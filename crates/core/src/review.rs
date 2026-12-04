//! Planning and review reads that `taskapp` and the MCP server share: the day's plan, metrics, forecast, focus log.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde_json::{Value, json};

use crate::{
    Bucket, ChangeSource, Db, Error, EventInput, FieldRef, Filter, FixedField, Forecast,
    ForecastQuery, Measure, Metrics, MetricsQuery, MetricsScope, Op, Result, cycles, events, focus,
    forecast, issues, metrics, references,
};

/// `YYYY-MM-DD`.
///
/// # Errors
/// `Invalid` for anything else.
pub fn date(text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|_| Error::Invalid(format!("not a date (YYYY-MM-DD): {text}")))
}

/// 90m, 2h, 1h30m or plain minutes.
///
/// # Errors
/// `Invalid` for anything else, a zero length or more than 24h.
pub fn minutes(text: &str) -> Result<i64> {
    let bad = || Error::Invalid(format!("not a length (90m, 2h, 1h30m): {text}"));
    let (h, m) = match text.split_once('h') {
        Some((h, m)) => (h, m.trim_end_matches('m')),
        None => ("0", text.trim_end_matches('m')),
    };
    let part = |s: &str| {
        if s.is_empty() {
            Ok(0)
        } else {
            s.parse::<i64>().map_err(|_| bad())
        }
    };
    let total = part(h)?
        .checked_mul(60)
        .and_then(|h| h.checked_add(part(m).ok()?))
        .ok_or_else(bad)?;
    if total <= 0 {
        return Err(bad());
    }
    // A time block is within a day; anything longer is a typo, and huge values would overflow the end time.
    if total > 24 * 60 {
        return Err(Error::Invalid(format!(
            "a time block is at most 24h: {text}"
        )));
    }
    Ok(total)
}

/// Time-blocks an issue: an event linked to it, starting `at` (HH:MM) on `day`.
///
/// # Errors
/// `Invalid` for a bad time or length, `NotFound` for an unknown issue.
pub async fn plan_add(
    db: &Db,
    key: &str,
    day: NaiveDate,
    at: &str,
    length: &str,
    src: ChangeSource,
) -> Result<Value> {
    let issue = issues::get_by_key(db, key).await?;
    let start = day.and_time(
        NaiveTime::parse_from_str(at, "%H:%M")
            .map_err(|_| Error::Invalid(format!("not a time (HH:MM): {at}")))?,
    );
    let input = EventInput {
        title: format!("{} {}", issue.key, issue.title),
        starts_at: start,
        ends_at: Some(start + Duration::minutes(minutes(length)?)),
        all_day: false,
        place: None,
        notes: String::new(),
        icon: None,
        color: None,
        archived: false,
    };
    let event = events::create(db, input, src).await?;
    events::link(db, event.id, issue.id, src).await?;
    to_value(events::get(db, event.id).await?)
}

/// The day's time blocks (events linked to issues) with planned and done minutes.
///
/// # Errors
/// Fails on a database error.
pub async fn plan_day(db: &Db, day: NaiveDate) -> Result<Value> {
    let (mut blocks, mut planned, mut done) = (vec![], 0, 0);
    for e in events::list(db, Some(day), Some(day)).await? {
        if e.all_day || e.issue_ids.is_empty() {
            continue;
        }
        let mut linked = vec![];
        for id in &e.issue_ids {
            linked.push(issues::get(db, *id).await?);
        }
        let mins = e.ends_at.map_or(0, |end| (end - e.starts_at).num_minutes());
        let finished = linked.iter().all(|i| i.completed_at.is_some());
        planned += mins;
        if finished {
            done += mins;
        }
        blocks.push(json!({
            "event_id": e.id, "start": e.starts_at, "end": e.ends_at, "minutes": mins, "done": finished,
            "issues": linked.iter().map(|i| json!({ "key": i.key, "title": i.title, "done": i.completed_at.is_some() })).collect::<Vec<_>>(),
        }));
    }
    Ok(json!({ "date": day, "blocks": blocks, "planned_minutes": planned, "done_minutes": done }))
}

fn range(spec: &str, today: NaiveDate) -> Result<(NaiveDate, NaiveDate)> {
    let first_month = today.month0() / 3 * 3 + 1;
    let from = match spec {
        "today" => today,
        "week" => today - Duration::days(i64::from(today.weekday().num_days_from_monday())),
        "month" => today.with_day(1).unwrap_or(today),
        "quarter" => NaiveDate::from_ymd_opt(today.year(), first_month, 1).unwrap_or(today),
        "year" => NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today),
        other => {
            let (a, b) = other.split_once("..").ok_or_else(|| {
                Error::Invalid(format!(
                    "range {other}: use today, week, month, quarter, year or FROM..TO"
                ))
            })?;
            return Ok((date(a)?, date(b)?));
        }
    };
    Ok((from, today))
}

/// Day buckets up to a month, week buckets up to about six months, month buckets beyond.
fn bucket(from: NaiveDate, to: NaiveDate) -> Bucket {
    match (to - from).num_days() {
        ..=30 => Bucket::Day,
        31..=182 => Bucket::Week,
        _ => Bucket::Month,
    }
}

/// Delivery numbers for a range (today, week, month, quarter, year or FROM..TO) or a cycle's own dates.
///
/// # Errors
/// `Invalid` for a bad range, `NotFound` for an unknown project, label or cycle.
pub async fn metrics_for(
    db: &Db,
    range_spec: &str,
    cycle: Option<&str>,
    project: Option<&str>,
    label: Option<&str>,
    points: bool,
) -> Result<Metrics> {
    let today = metrics::today(db).await?;
    let mut parts = vec![];
    let mut has = |field, ids: Vec<i64>| {
        parts.push(Filter::Cond {
            field: FieldRef::Fixed(field),
            op: Op::In,
            value: json!(ids),
        });
    };
    if let Some(p) = references::project(db, project).await? {
        has(FixedField::Project, vec![p.0]);
    }
    if let Some(name) = label {
        let ids = references::labels(db, &[name.to_owned()]).await?;
        has(FixedField::Label, ids.iter().map(|l| l.0).collect());
    }
    let (scope, from, to) = if let Some(id) = references::cycle(db, cycle).await? {
        let all = cycles::list(db).await?;
        let c = all
            .iter()
            .find(|x| x.id == id)
            .ok_or_else(|| Error::NotFound(format!("cycle {}", id.0)))?;
        (MetricsScope::Cycle(id), c.start_date, c.end_date)
    } else {
        let (from, to) = range(range_spec, today)?;
        (MetricsScope::Range { from, to }, from, to)
    };
    let q = MetricsQuery {
        scope,
        bucket: bucket(from, to),
        filter: (!parts.is_empty()).then_some(Filter::And(parts)),
        measure: if points {
            Measure::Points
        } else {
            Measure::Count
        },
    };
    metrics::metrics_on(db, q, today).await
}

/// When the open issues of a project or a cycle are likely done.
///
/// # Errors
/// `NotFound` for an unknown project or cycle.
pub async fn forecast_for_names(
    db: &Db,
    project: Option<&str>,
    cycle: Option<&str>,
) -> Result<Forecast> {
    let project = references::project(db, project).await?;
    let q = ForecastQuery {
        filter: project.map(|p| Filter::Cond {
            field: FieldRef::Fixed(FixedField::Project),
            op: Op::In,
            value: json!([p.0]),
        }),
        cycle: references::cycle(db, cycle).await?,
    };
    forecast::forecast_for(db, q).await
}

/// Focus sessions (newest first) for an issue key or all, over `day`, `week`, `month` or `all`, with the total.
///
/// # Errors
/// `Invalid` for a bad range, `NotFound` for an unknown issue.
pub async fn focus_log(db: &Db, key: Option<&str>, range_spec: Option<&str>) -> Result<Value> {
    let issue = match key {
        Some(key) => Some(issues::get_by_key(db, key).await?.id),
        None => None,
    };
    let back = match range_spec {
        None | Some("all") => None,
        Some("day") => Some(0),
        Some("week") => Some(6),
        Some("month") => Some(29),
        Some(other) => {
            return Err(Error::Invalid(format!(
                "range is day, week, month or all, not {other}"
            )));
        }
    };
    let (from, to) = match back {
        Some(back) => {
            let today = metrics::today(db).await?;
            (Some(today - Duration::days(back)), Some(today))
        }
        None => (None, None),
    };
    let sessions = focus::log(db, issue, from, to).await?;
    let secs: i64 = sessions
        .iter()
        .map(|s| {
            (s.ended_at.unwrap_or_else(Utc::now) - s.started_at)
                .num_seconds()
                .max(0)
        })
        .sum();
    Ok(json!({ "sessions": sessions, "total_minutes": secs / 60 }))
}

fn to_value<T: serde::Serialize>(v: T) -> Result<Value> {
    serde_json::to_value(v).map_err(|e| Error::Invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::minutes;

    #[test]
    fn lengths() {
        assert_eq!(minutes("90m").expect("ok"), 90);
        assert_eq!(minutes("2h").expect("ok"), 120);
        assert_eq!(minutes("1h30m").expect("ok"), 90);
        assert_eq!(minutes("45").expect("ok"), 45);
        assert!(minutes("0m").is_err() && minutes("abc").is_err() && minutes("").is_err());
    }

    #[test]
    fn absurd_lengths_are_refused_not_a_panic() {
        assert_eq!(minutes("24h").expect("a day is fine"), 1440);
        for text in ["24h1m", "200000000000m", "9999999999999999h"] {
            let err = minutes(text).expect_err(text).to_string();
            assert!(err.contains("24h"), "{text}: {err}");
        }
    }
}
