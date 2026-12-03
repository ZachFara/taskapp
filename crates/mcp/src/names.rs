//! Lets every tool take a name where it takes an id: statuses, projects, cycles, labels, milestones and properties
//! are turned into ids (or property keys) with the same resolver the CLI uses, before the tool runs.

use serde_json::{Map, Value, json};
use taskapp_core::{Db, ProjectId, Result, references};

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_owned)
}

/// The id fields of one object: a `NewIssue`, an `IssuePatch`, a project or a tool's own arguments.
/// `project_status` reads `status_id` as a project's status rather than an issue's.
async fn fix(db: &Db, o: &mut Map<String, Value>, project_status: bool) -> Result<()> {
    if let Some(s) = text(o.get("status_id")) {
        let id = if project_status {
            Some(references::project_status(db, &s).await?.0)
        } else {
            references::status(db, Some(&s)).await?.map(|i| i.0)
        };
        o.insert("status_id".into(), json!(id));
    }
    if let Some(s) = text(o.get("project_id")) {
        let id = references::project(db, Some(&s)).await?.map(|p| p.0);
        o.insert("project_id".into(), json!(id));
    }
    if let Some(s) = text(o.get("cycle_id")) {
        let id = references::cycle(db, Some(&s)).await?.map(|c| c.0);
        o.insert("cycle_id".into(), json!(id));
    }
    if let Some(s) = text(o.get("milestone_id")) {
        let project = o.get("project_id").and_then(Value::as_i64).map(ProjectId);
        let id = references::milestone(db, project, &s).await?.0;
        o.insert("milestone_id".into(), json!(id));
    }
    if let Some(Value::Array(items)) = o.get_mut("label_ids") {
        for item in items.iter_mut() {
            if let Some(s) = item.as_str() {
                let ids = references::labels(db, &[s.to_owned()]).await?;
                *item = json!(ids.first().map(|l| l.0));
            }
        }
    }
    Ok(())
}

/// A property tool's property, given by key or name.
async fn property(db: &Db, tool: &str, o: &mut Map<String, Value>) -> Result<()> {
    let k = match tool {
        "set_property" => "property",
        "rename_property"
        | "change_property_kind"
        | "delete_property"
        | "set_property_applies_to" => "key",
        _ => return Ok(()),
    };
    if let Some(s) = text(o.get(k)) {
        o.insert(k.into(), json!(references::property(db, &s).await?));
    }
    Ok(())
}

/// An insights scope: `{"Project": name}` or `{"Cycle": name}`.
async fn scope_ids(db: &Db, scope: &mut Map<String, Value>) -> Result<()> {
    if let Some(s) = text(scope.get("Project")) {
        let id = references::project(db, Some(&s)).await?.map(|p| p.0);
        scope.insert("Project".into(), json!(id));
    }
    if let Some(s) = text(scope.get("Cycle")) {
        let id = references::cycle(db, Some(&s)).await?.map(|c| c.0);
        scope.insert("Cycle".into(), json!(id));
    }
    Ok(())
}

/// The tool's arguments with every name replaced by its id. Numbers and nulls pass through unchanged.
///
/// # Errors
/// `NotFound` naming the unknown name and the close ones, or `Conflict` for a name two things share.
pub async fn resolve(db: &Db, tool: &str, mut args: Value) -> Result<Value> {
    let Some(o) = args.as_object_mut() else {
        return Ok(args);
    };
    let project_tool = matches!(tool, "update_project" | "get_project");
    if project_tool && let Some(s) = text(o.get("id")) {
        let id = references::project(db, Some(&s)).await?.map(|p| p.0);
        o.insert("id".into(), json!(id));
    }
    property(db, tool, o).await?;
    if let Some(Value::Object(scope)) = o.get_mut("scope") {
        scope_ids(db, scope).await?;
    }
    fix(db, o, project_tool).await?;
    for k in ["patch", "overrides"] {
        if let Some(Value::Object(inner)) = o.get_mut(k) {
            fix(db, inner, false).await?;
        }
    }
    if let Some(Value::Array(items)) = o.get_mut("items") {
        for item in items {
            if let Some(Value::Object(patch)) = item.get_mut("patch") {
                fix(db, patch, false).await?;
            }
        }
    }
    Ok(args)
}
