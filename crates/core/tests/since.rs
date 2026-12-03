//! Undo in the app walks back the owner's own steps; others' steps are reverted on purpose, one at a time;
//! and the Since you looked report lists what others changed after the marker.

use chrono::{Duration, Utc};
use taskapp_core::{
    ChangeSource, Db, Error, Issue, IssuePatch, NewIssue, comments, history, issues, labels, since,
    undo,
};

type R = Result<(), Box<dyn std::error::Error>>;
const UI: ChangeSource = ChangeSource::Ui;
const CLI: ChangeSource = ChangeSource::Cli;

fn new(title: &str) -> NewIssue {
    NewIssue {
        title: title.into(),
        ..NewIssue::default()
    }
}

async fn rename(db: &Db, who: ChangeSource, label: &str, i: &Issue, t: &str) -> Result<(), Error> {
    let patch = IssuePatch {
        title: Some(t.into()),
        ..IssuePatch::default()
    };
    history::step(label, async { issues::update(db, i.id, patch, who).await }).await?;
    Ok(())
}

async fn title(db: &Db, i: &Issue) -> Result<String, Error> {
    Ok(issues::get(db, i.id).await?.title)
}

#[tokio::test]
async fn own_undo_skips_steps_by_others() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    let b = issues::create(&db, new("ABC b"), UI).await?;
    rename(&db, UI, "Rename a", &a, "ABC a2").await?;
    rename(&db, CLI, "AI renames b", &b, "ABC b2").await?;
    assert_eq!(
        undo::undo_status_for(&db, UI).await?.undo.as_deref(),
        Some("Rename a")
    );
    undo::undo_for(&db, UI).await?;
    assert_eq!(title(&db, &a).await?, "ABC a");
    assert_eq!(title(&db, &b).await?, "ABC b2", "the AI's step stays");
    assert!(
        undo::undo_for(&db, UI).await.is_err(),
        "nothing of mine left"
    );
    undo::redo_for(&db, UI).await?;
    assert_eq!(title(&db, &a).await?, "ABC a2");
    Ok(())
}

#[tokio::test]
async fn own_redo_skips_steps_others_undid() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    rename(&db, CLI, "AI renames a", &a, "ABC a2").await?;
    undo::undo_for(&db, CLI).await?;
    assert_eq!(undo::undo_status_for(&db, UI).await?.redo, None);
    assert!(undo::redo_for(&db, UI).await.is_err());
    Ok(())
}

#[tokio::test]
async fn revert_takes_back_one_given_step_once() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    let b = issues::create(&db, new("ABC b"), UI).await?;
    rename(&db, CLI, "AI renames a", &a, "ABC a2").await?;
    rename(&db, CLI, "AI renames b", &b, "ABC b2").await?;
    let report = since::report_from(&db, Utc::now() - Duration::hours(1)).await?;
    let older = report
        .steps
        .iter()
        .find(|s| s.label == "AI renames a")
        .and_then(|s| s.step)
        .ok_or("no step")?;
    undo::revert(&db, older).await?;
    assert_eq!(title(&db, &a).await?, "ABC a");
    assert_eq!(title(&db, &b).await?, "ABC b2", "the newer step stays");
    assert!(
        undo::revert(&db, older).await.is_err(),
        "a reverted step cannot be reverted twice"
    );
    Ok(())
}

#[tokio::test]
async fn revert_refuses_when_the_owner_changed_it_since() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    rename(&db, CLI, "AI renames a", &a, "ABC a2").await?;
    let step = since::report_from(&db, Utc::now() - Duration::hours(1))
        .await?
        .steps[0]
        .step
        .ok_or("no step")?;
    rename(&db, UI, "Rename a", &a, "ABC mine").await?;
    let err = undo::revert(&db, step)
        .await
        .err()
        .ok_or("expected a conflict")?;
    assert!(matches!(err, Error::Conflict(_)), "{err:?}");
    assert_eq!(title(&db, &a).await?, "ABC mine");
    Ok(())
}

#[tokio::test]
async fn report_groups_others_steps_and_marking_seen_empties_it() -> R {
    let db = Db::open_in_memory().await?;
    let start = Utc::now() - Duration::seconds(1);
    issues::create(&db, new("ABC mine"), UI).await?;
    let (x, _) = history::step("Filed 2 issues", async {
        let x = issues::create(&db, new("ABC x"), CLI).await?;
        let y = issues::create(&db, new("ABC y"), CLI).await?;
        comments::add_comment(&db, x.id, "checked first", None, CLI).await?;
        Ok((x, y))
    })
    .await?;
    let report = since::report_from(&db, start).await?;
    assert_eq!(report.filed_by_you, 1);
    assert_eq!(report.steps.len(), 1, "{:?}", report.steps);
    let s = &report.steps[0];
    assert_eq!((s.label.as_str(), s.source), ("Filed 2 issues", CLI));
    assert_eq!(s.created.len(), 2);
    assert_eq!(s.commented, vec![x.id]);
    assert!(s.changed.is_empty(), "creating is not also changing");
    assert_eq!(report.issues.len(), 2);

    since::mark_seen(&db, report.until).await?;
    let after = since::report(&db).await?;
    assert!(after.steps.is_empty(), "{:?}", after.steps);
    assert_eq!(after.since, report.until);
    Ok(())
}

#[tokio::test]
async fn reverted_steps_leave_the_report() -> R {
    let db = Db::open_in_memory().await?;
    let start = Utc::now() - Duration::seconds(1);
    history::step("AI files one", async {
        issues::create(&db, new("ABC x"), CLI).await
    })
    .await?;
    let step = since::report_from(&db, start).await?.steps[0]
        .step
        .ok_or("no step")?;
    undo::revert(&db, step).await?;
    assert_eq!(since::report_from(&db, start).await?.steps.len(), 0);
    Ok(())
}

#[tokio::test]
async fn an_agents_name_is_recorded_per_step_and_named_in_the_report() -> R {
    let db = Db::open_in_memory().await?;
    let start = Utc::now() - Duration::seconds(1);
    let a = history::as_agent(Some("  Curia ".into()), async {
        history::step("Filed a", issues::create(&db, new("ABC a"), CLI)).await
    })
    .await?;
    rename(&db, CLI, "Rename a", &a, "ABC a2").await?;
    let report = since::report_from(&db, start).await?;
    let names: Vec<_> = report.steps.iter().map(|s| s.agent.as_deref()).collect();
    assert_eq!(
        names,
        vec![None, Some("Curia")],
        "newest first, name trimmed"
    );
    let log = history::list_for(&db, "issue", &a.id.0.to_string()).await?;
    assert_eq!(log[0].agent.as_deref(), Some("Curia"));
    assert_eq!(log.last().ok_or("no change")?.agent, None);
    Ok(())
}

#[tokio::test]
async fn ai_undo_walks_back_cli_and_agent_steps_never_the_owners() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    let b = issues::create(&db, new("ABC b"), UI).await?;
    rename(&db, CLI, "AI renames a", &a, "ABC a2").await?;
    rename(&db, UI, "Rename b", &b, "ABC mine").await?;
    let agent = ChangeSource::Agent;
    assert_eq!(
        undo::undo_status_for(&db, agent).await?.undo.as_deref(),
        Some("AI renames a")
    );
    undo::undo_for(&db, agent).await?;
    assert_eq!(title(&db, &a).await?, "ABC a");
    assert_eq!(title(&db, &b).await?, "ABC mine", "the owner's step stays");
    undo::redo_for(&db, CLI).await?;
    assert_eq!(title(&db, &a).await?, "ABC a2");
    Ok(())
}

async fn step_of(db: &Db, label: &str) -> Result<i64, Box<dyn std::error::Error>> {
    let report = since::report_from(db, Utc::now() - Duration::hours(1)).await?;
    let s = report.steps.iter().find(|s| s.label == label);
    Ok(s.and_then(|s| s.step).ok_or("no step")?)
}

#[tokio::test]
async fn revert_refuses_when_the_owner_used_the_ais_new_label_since() -> R {
    let db = Db::open_in_memory().await?;
    let a = issues::create(&db, new("ABC a"), UI).await?;
    let l = history::step("AI makes label", async {
        labels::create(&db, "zzz", "blue", None, ChangeSource::Agent).await
    })
    .await?;
    history::step("Owner labels a", labels::add_label(&db, a.id, l.id, UI)).await?;
    let err = undo::revert(&db, step_of(&db, "AI makes label").await?)
        .await
        .err()
        .ok_or("expected a conflict")?;
    assert!(
        matches!(&err, Error::Conflict(m) if m.contains(&a.key)),
        "{err:?}"
    );
    assert_eq!(issues::get(&db, a.id).await?.label_ids, vec![l.id]);
    Ok(())
}

#[tokio::test]
async fn revert_refuses_to_archive_an_ai_issue_the_owner_commented_on() -> R {
    let db = Db::open_in_memory().await?;
    let i = history::step("AI files", async {
        issues::create(&db, new("ABC ai"), ChangeSource::Agent).await
    })
    .await?;
    history::step(
        "Owner comments",
        comments::add_comment(&db, i.id, "my comment", None, UI),
    )
    .await?;
    let err = undo::revert(&db, step_of(&db, "AI files").await?)
        .await
        .err()
        .ok_or("expected a conflict")?;
    assert!(
        matches!(&err, Error::Conflict(m) if m.contains(&i.key)),
        "{err:?}"
    );
    assert_eq!(issues::get(&db, i.id).await?.archived_at, None);
    Ok(())
}

#[tokio::test]
async fn the_first_report_fixes_the_line_a_day_back() -> R {
    let db = Db::open_in_memory().await?;
    let first = since::report(&db).await?.since;
    let day_ago = Utc::now() - Duration::days(1);
    assert!((first - day_ago).num_seconds().abs() < 60, "{first}");
    let stored = taskapp_core::settings::get::<chrono::DateTime<Utc>>(&db, since::SEEN_KEY).await?;
    assert_eq!(stored, Some(first), "the line is stored, not rolling");
    assert_eq!(since::report(&db).await?.since, first);
    assert_eq!(
        undo::undo_status(&db).await?.undo,
        None,
        "written without history"
    );
    Ok(())
}
