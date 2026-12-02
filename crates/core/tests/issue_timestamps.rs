use std::time::Duration;

use serde_json::json;
use taskapp_core::{
    BulkPatch, ChangeSource, Db, Error, IssueId, IssuePatch, NewIssue, PropertyAppliesTo,
    PropertyDef, PropertyKind, Relation, RelationKind, bulk, comments, cycles, history, issues,
    labels, links, projects, properties, relations, undo,
};

type R = Result<(), Box<dyn std::error::Error>>;
const UI: ChangeSource = ChangeSource::Ui;

async fn make(db: &Db, title: &str) -> Result<IssueId, Error> {
    let new = NewIssue {
        title: title.into(),
        ..NewIssue::default()
    };
    Ok(issues::create(db, new, UI).await?.id)
}

fn set(p: IssuePatch) -> IssuePatch {
    p
}

/// Runs one write and records `what` in `missed` unless the issue's `updated_at` moved forward.
async fn bumps<T>(
    db: &Db,
    id: IssueId,
    what: &'static str,
    missed: &mut Vec<&'static str>,
    write: impl Future<Output = Result<T, Error>>,
) -> Result<(), Error> {
    let before = issues::get(db, id).await?.updated_at;
    tokio::time::sleep(Duration::from_millis(5)).await;
    write.await?;
    if issues::get(db, id).await?.updated_at <= before {
        missed.push(what);
    }
    Ok(())
}

#[tokio::test]
async fn field_edits_bump_updated_at() -> R {
    let db = Db::open_in_memory().await?;
    let id = make(&db, "a").await?;
    let m = &mut vec![];
    let edit = |p| issues::update(&db, id, p, UI);
    bumps(
        &db,
        id,
        "title",
        m,
        edit(set(IssuePatch {
            title: Some("a2".into()),
            ..IssuePatch::default()
        })),
    )
    .await?;
    bumps(
        &db,
        id,
        "description",
        m,
        edit(set(IssuePatch {
            description: Some("- [ ] x".into()),
            ..IssuePatch::default()
        })),
    )
    .await?;
    bumps(
        &db,
        id,
        "priority",
        m,
        edit(set(IssuePatch {
            priority: Some(2),
            ..IssuePatch::default()
        })),
    )
    .await?;
    assert!(m.is_empty(), "did not bump updated_at: {m:?}");
    Ok(())
}

#[tokio::test]
async fn project_cycle_and_parent_moves_bump_updated_at() -> R {
    let db = Db::open_in_memory().await?;
    let (id, other) = (make(&db, "a").await?, make(&db, "b").await?);
    let project = projects::create(&db, "alpha", "Alpha", None, None, UI).await?;
    let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).ok_or("date")?;
    let end = day.succ_opt().ok_or("date")?;
    let cycle = cycles::create(
        &db,
        None,
        day,
        end,
        taskapp_core::palette::Look::default(),
        UI,
    )
    .await?;
    let m = &mut vec![];
    let edit = |p| issues::update(&db, id, p, UI);
    bumps(
        &db,
        id,
        "project move",
        m,
        edit(set(IssuePatch {
            project_id: Some(Some(project.id)),
            ..IssuePatch::default()
        })),
    )
    .await?;
    bumps(
        &db,
        id,
        "cycle move",
        m,
        edit(set(IssuePatch {
            cycle_id: Some(Some(cycle.id)),
            ..IssuePatch::default()
        })),
    )
    .await?;
    bumps(
        &db,
        id,
        "parent move",
        m,
        edit(set(IssuePatch {
            parent_id: Some(Some(other)),
            ..IssuePatch::default()
        })),
    )
    .await?;
    assert!(m.is_empty(), "did not bump updated_at: {m:?}");
    Ok(())
}

#[tokio::test]
async fn labels_and_properties_bump_updated_at() -> R {
    let db = Db::open_in_memory().await?;
    let id = make(&db, "a").await?;
    let label = labels::create(&db, "bug", "red", None, UI).await?;
    let def = PropertyDef {
        key: "owner".into(),
        name: "owner".into(),
        kind: PropertyKind::Text,
        options: vec![],
        project_id: None,
        position: 0,
        applies_to: PropertyAppliesTo::Both,
    };
    properties::create_def(&db, def, UI).await?;
    let m = &mut vec![];
    bumps(
        &db,
        id,
        "label add",
        m,
        labels::add_label(&db, id, label.id, UI),
    )
    .await?;
    bumps(
        &db,
        id,
        "label remove",
        m,
        labels::remove_label(&db, id, label.id, UI),
    )
    .await?;
    bumps(
        &db,
        id,
        "property value",
        m,
        properties::set_value(&db, id, "owner", Some(json!("sam")), UI),
    )
    .await?;
    assert!(m.is_empty(), "did not bump updated_at: {m:?}");
    Ok(())
}

#[tokio::test]
async fn relations_and_links_bump_updated_at() -> R {
    let db = Db::open_in_memory().await?;
    let (id, other) = (make(&db, "a").await?, make(&db, "b").await?);
    let rel = Relation {
        from: id,
        to: other,
        kind: RelationKind::new("related"),
    };
    let m = &mut vec![];
    bumps(
        &db,
        other,
        "relation add (far end)",
        m,
        relations::add(&db, rel.clone(), UI),
    )
    .await?;
    bumps(
        &db,
        id,
        "relation remove",
        m,
        relations::remove(&db, rel, UI),
    )
    .await?;
    let link = links::add(&db, id, "https://example.com", None, None, UI).await?;
    bumps(&db, id, "link remove", m, links::remove(&db, link.id, UI)).await?;
    bumps(
        &db,
        id,
        "link add",
        m,
        links::add(&db, id, "https://example.org", None, None, UI),
    )
    .await?;
    assert!(m.is_empty(), "did not bump updated_at: {m:?}");
    Ok(())
}

#[tokio::test]
async fn bulk_archive_undo_and_redo_bump_updated_at() -> R {
    let db = Db::open_in_memory().await?;
    let id = make(&db, "a").await?;
    let m = &mut vec![];
    let prio = BulkPatch {
        patch: IssuePatch {
            priority: Some(3),
            ..IssuePatch::default()
        },
        ..BulkPatch::default()
    };
    bumps(
        &db,
        id,
        "bulk update",
        m,
        Box::pin(bulk::update(&db, &[id], prio, UI)),
    )
    .await?;
    let archive = BulkPatch {
        archive: Some(true),
        ..BulkPatch::default()
    };
    bumps(
        &db,
        id,
        "bulk archive",
        m,
        Box::pin(bulk::update(&db, &[id], archive, UI)),
    )
    .await?;
    let one = set(IssuePatch {
        priority: Some(1),
        ..IssuePatch::default()
    });
    history::step("t", issues::update(&db, id, one, UI)).await?;
    bumps(&db, id, "undo", m, undo::undo(&db)).await?;
    bumps(&db, id, "redo", m, undo::redo(&db)).await?;
    assert!(m.is_empty(), "did not bump updated_at: {m:?}");
    Ok(())
}

/// A comment is its own record, not an edit of the issue (Linear does the same).
#[tokio::test]
async fn a_comment_does_not_modify_the_issue() -> R {
    let db = Db::open_in_memory().await?;
    let id = make(&db, "a").await?;
    let before = issues::get(&db, id).await?.updated_at;
    tokio::time::sleep(Duration::from_millis(5)).await;
    comments::add_comment(&db, id, "hi", None, UI).await?;
    assert_eq!(issues::get(&db, id).await?.updated_at, before);
    Ok(())
}
