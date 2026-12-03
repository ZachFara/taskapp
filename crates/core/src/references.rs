//! Names to ids, the one way the CLI and the MCP server read a status, project, cycle, label, milestone or property.
//! A number is taken as an id; anything else must equal a name exactly, ignoring case.

use crate::{
    CycleId, Db, Error, LabelId, MilestoneId, ProjectId, ProjectStatusId, Result, StatusId, cycles,
    labels, project_statuses, projects, properties, statuses,
};

/// Edit distance, for "did you mean" lists.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// A name containing the input (or inside it), or at most two edits away.
fn close(name: &str, input: &str) -> bool {
    let (n, i) = (name.to_lowercase(), input.to_lowercase());
    n.contains(&i) || i.contains(&n) || distance(&n, &i) <= 2
}

/// `candidates` are each id with the names it answers to.
fn resolve(kind: &str, input: &str, candidates: &[(i64, Vec<&str>)]) -> Result<i64> {
    if let Ok(id) = input.parse::<i64>() {
        return Ok(id);
    }
    let mut matches = candidates
        .iter()
        .filter(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(input)))
        .map(|(id, _)| *id);
    let Some(id) = matches.next() else {
        let near: Vec<&str> = candidates
            .iter()
            .filter_map(|(_, names)| names.first().copied())
            .filter(|n| close(n, input))
            .take(5)
            .collect();
        return Err(Error::NotFound(if near.is_empty() {
            format!("{kind} {input}")
        } else {
            format!("{kind} {input}; close: {}", near.join(", "))
        }));
    };
    if matches.any(|other| other != id) {
        return Err(Error::Conflict(format!(
            "ambiguous {kind} {input}; use an id"
        )));
    }
    Ok(id)
}

/// # Errors
/// `NotFound` (with close names) or `Conflict` when two statuses share the name.
pub async fn status(db: &Db, input: Option<&str>) -> Result<Option<StatusId>> {
    let Some(input) = input else { return Ok(None) };
    let all = statuses::list(db).await?;
    let c: Vec<_> = all
        .iter()
        .map(|s| (s.id.0, vec![s.name.as_str()]))
        .collect();
    resolve("status", input, &c).map(|id| Some(StatusId(id)))
}

/// A project's id, name or slug.
///
/// # Errors
/// `NotFound` (with close names) or `Conflict` when two projects share the name.
pub async fn project(db: &Db, input: Option<&str>) -> Result<Option<ProjectId>> {
    let Some(input) = input else { return Ok(None) };
    let all = projects::list(db).await?;
    let c: Vec<_> = all
        .iter()
        .map(|p| (p.id.0, vec![p.name.as_str(), p.slug.as_str()]))
        .collect();
    resolve("project", input, &c).map(|id| Some(ProjectId(id)))
}

/// # Errors
/// `NotFound` (with close names) or `Conflict` when two cycles share the name.
pub async fn cycle(db: &Db, input: Option<&str>) -> Result<Option<CycleId>> {
    let Some(input) = input else { return Ok(None) };
    let all = cycles::list(db).await?;
    let c: Vec<_> = all
        .iter()
        .filter_map(|c| c.name.as_deref().map(|n| (c.id.0, vec![n])))
        .collect();
    resolve("cycle", input, &c).map(|id| Some(CycleId(id)))
}

/// # Errors
/// `NotFound` (with close names) for the first unknown label, or `Conflict`.
pub async fn labels(db: &Db, inputs: &[String]) -> Result<Vec<LabelId>> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let all = labels::list(db).await?;
    let c: Vec<_> = all
        .iter()
        .map(|l| (l.id.0, vec![l.name.as_str()]))
        .collect();
    inputs
        .iter()
        .map(|input| resolve("label", input, &c).map(LabelId))
        .collect()
}

/// A milestone in `project`, or in any project when none is given.
///
/// # Errors
/// `NotFound` (with close names) or `Conflict` when the name is in two projects.
pub async fn milestone(db: &Db, project: Option<ProjectId>, input: &str) -> Result<MilestoneId> {
    let ids = match project {
        Some(p) => vec![p],
        None => projects::list(db)
            .await?
            .into_iter()
            .map(|p| p.id)
            .collect(),
    };
    let mut all = Vec::new();
    for p in ids {
        all.extend(projects::list_milestones(db, p).await?);
    }
    let c: Vec<_> = all
        .iter()
        .map(|m| (m.id.0, vec![m.name.as_str()]))
        .collect();
    resolve("milestone", input, &c).map(MilestoneId)
}

/// The status a project can have (On track, Paused and so on), as opposed to an issue's status.
///
/// # Errors
/// `NotFound` (with close names) or `Conflict`.
pub async fn project_status(db: &Db, input: &str) -> Result<ProjectStatusId> {
    let all = project_statuses::list(db).await?;
    let c: Vec<_> = all
        .iter()
        .map(|s| (s.id.0, vec![s.name.as_str()]))
        .collect();
    resolve("project status", input, &c).map(ProjectStatusId)
}

/// A property's key, given its key or its name.
///
/// # Errors
/// `NotFound` (with close names) or `Conflict` when the name belongs to two properties.
pub async fn property(db: &Db, input: &str) -> Result<String> {
    let all = properties::list_defs(db).await?;
    if let Some(d) = all.iter().find(|d| d.key == input) {
        return Ok(d.key.clone());
    }
    let mut matches = all
        .iter()
        .filter(|d| d.key.eq_ignore_ascii_case(input) || d.name.eq_ignore_ascii_case(input));
    match (matches.next(), matches.next()) {
        (Some(d), None) => Ok(d.key.clone()),
        (Some(_), Some(_)) => Err(Error::Conflict(format!(
            "ambiguous property {input}; use its key"
        ))),
        (None, _) => {
            let near: Vec<&str> = all
                .iter()
                .filter(|d| close(&d.name, input) || close(&d.key, input))
                .map(|d| d.key.as_str())
                .take(5)
                .collect();
            Err(Error::NotFound(if near.is_empty() {
                format!("property {input}")
            } else {
                format!("property {input}; close: {}", near.join(", "))
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_names_are_listed_and_far_ones_not() {
        let c = vec![
            (1, vec!["Cairn", "cairn"]),
            (2, vec!["Curia"]),
            (3, vec!["Home"]),
        ];
        let err = resolve("project", "Cairnn", &c)
            .expect_err("misspelled")
            .to_string();
        assert_eq!(err, "not found: project Cairnn; close: Cairn");
        let err = resolve("project", "Zebra", &c)
            .expect_err("unknown")
            .to_string();
        assert_eq!(err, "not found: project Zebra");
        assert_eq!(resolve("project", "CAIRN", &c).expect("any case"), 1);
        assert_eq!(resolve("project", "7", &c).expect("an id"), 7);
    }
}
