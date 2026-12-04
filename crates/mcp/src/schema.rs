//! Input schemas for `tools/list`, and the boundary fallback for clients that send every value as a string.
//!
//! Each tool lists its argument names in `SPEC`. A name has one type everywhere (`code`) unless the entry
//! overrides it as `name=code`. Codes: i integer, n number, s string, b boolean, a array, o object, x anything,
//! I id or name (integer or string), L name, id or list of them; a trailing `?` also allows null.

use serde_json::{Map, Value, json};

const SPEC: &[(&str, &str)] = &[
    ("search_issues", "text limit"),
    ("query_view", "def view_id"),
    ("get_issue", "key"),
    (
        "create_issue",
        "title description status_id priority project_id milestone_id parent_id cycle_id label_ids start_date due estimate_minutes points repeat properties created_at completed_at migration",
    ),
    ("update_issue", "key patch"),
    ("archive_issue", "key"),
    ("add_comment", "key body created_at"),
    ("add_relation", "from_key to_key kind"),
    ("remove_relation", "from_key to_key kind"),
    (
        "create_property",
        "key name kind options project_id position applies_to",
    ),
    ("set_property_applies_to", "key applies_to"),
    ("rename_property", "key new_name"),
    ("change_property_kind", "key kind options"),
    ("delete_property", "key"),
    ("set_property", "key property value"),
    ("create_status", "name category color icon"),
    ("create_project", "slug name icon color"),
    ("create_milestone", "project_id name target_date"),
    ("create_cycle", "start_date end_date name icon color"),
    ("list_events", "from to"),
    (
        "create_event",
        "title starts_at ends_at all_day place notes icon color",
    ),
    ("link_event", "id=i key"),
    ("create_label", "name color icon"),
    (
        "update_project",
        "id name description doc_link start_date target_date status_id priority label_ids properties",
    ),
    ("bulk_update", "items"),
    ("import_csv_plan", "csv map"),
    ("import_apply", "plan"),
    ("set_points", "key points"),
    ("insights_progress", "scope measure from to"),
    ("insights_velocity", "scope measure periods"),
    ("get_history", "key"),
    ("save_view_as_template", "view_id name"),
    ("create_view_from_template", "template_id name"),
    ("reset_view_to_template", "view_id"),
    ("delete_view_template", "id=i"),
    ("create_template", "name slug icon color body"),
    ("update_template", "id=i name slug icon color body"),
    ("delete_template", "id=i"),
    ("apply_template", "id=i overrides"),
    ("workspace_setup", "name key timezone"),
    (
        "list_issues",
        "project=L status=L not_status=L priority=L label=L open sort limit",
    ),
    ("similar_issues", "text project limit"),
    ("api_describe", "name"),
    ("api_call", "name args"),
    ("attach_image", "key data mime comment_id alt"),
    ("get_project", "id"),
    ("defer_issue", "key until clear"),
    ("wait_issue", "key on until clear"),
    ("repeat_issue", "key rule clear skip"),
    ("link_issue", "key url title kind"),
    ("list_links", "key"),
    ("delete_issue", "key yes"),
    ("move_issue", "key project"),
    ("list_inbox", "limit"),
    (
        "process_inbox",
        "key do delegate defer next someday schedule at backlog trash as_next_action project",
    ),
    ("set_next_action", "project target"),
    ("create_project_status", "name category color"),
    ("label_add", "key label"),
    ("label_remove", "key label"),
    ("create_label_group", "name exclusive"),
    ("label_group_add", "group label"),
    ("label_group_remove", "label"),
    ("label_group_exclusive", "group exclusive"),
    ("delete_label_group", "group"),
    ("update_status", "name definition kind nudge_days"),
    ("set_cycle", "cycle goal goal_met rating notes"),
    ("list_comments", "key"),
    ("edit_comment", "comment_id body"),
    ("pin", "kind target title"),
    ("unpin", "id=i kind target"),
    ("focus_log", "key range"),
    ("plan_day", "date"),
    ("plan_add", "key at for date"),
    ("metrics", "range cycle project label points=b"),
    ("forecast", "project cycle"),
    ("create_goal", "title quarter description"),
    ("link_goal", "project goal"),
    ("list_decisions", "status"),
    ("get_decision", "id=i"),
    (
        "raise_decision",
        "question context options recommend mode external_id issues",
    ),
    ("answer_decision", "id=i option text note"),
];

/// The type of an argument name in every tool that does not override it.
fn code(name: &str) -> &'static str {
    match name {
        "limit" | "periods" | "nudge_days" | "rating" | "position" | "view_id" | "template_id"
        | "comment_id" | "goal" | "priority" | "parent_id" | "estimate_minutes" => "i",
        "points" => "n?",
        "start_date" | "target_date" => "s?",
        "id" | "project_id" | "status_id" | "cycle_id" | "milestone_id" => "I",
        "all_day" | "migration" | "clear" | "skip" | "yes" | "exclusive" | "open" | "do"
        | "someday" | "backlog" | "trash" | "as_next_action" => "b",
        "def" | "patch" | "overrides" | "properties" | "scope" | "map" | "body" | "plan"
        | "args" | "due" => "o",
        "label_ids" | "items" | "options" | "issues" => "a",
        "value" => "x",
        _ => "s",
    }
}

fn spec(tool: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let args = SPEC.iter().find(|r| r.0 == tool).map_or("", |r| r.1);
    args.split(' ')
        .filter(|a| !a.is_empty())
        .map(|a| a.split_once('=').unwrap_or((a, code(a))))
}

fn id_or_name() -> Value {
    json!({"type": ["integer", "string"]})
}

fn issue_fields() -> Value {
    json!({
        "title": {"type": "string"}, "description": {"type": "string"},
        "status_id": id_or_name(), "priority": {"type": "integer"},
        "project_id": id_or_name(), "milestone_id": id_or_name(), "parent_id": {"type": "integer"},
        "cycle_id": id_or_name(), "label_ids": {"type": "array", "items": id_or_name()},
        "start_date": {"type": "string", "description": "YYYY-MM-DD"},
        "due": due(), "estimate_minutes": {"type": "integer"}, "points": {"type": "number"},
        "repeat": {"type": "string"}, "properties": {"type": "object"},
    })
}

fn due() -> Value {
    json!({"type": "object", "description": "{\"Date\":\"2026-01-10\"} or {\"DateTime\":{\"utc\":\"2026-01-10T09:00:00Z\",\"tz\":\"Europe/Berlin\"}}",
        "properties": {"Date": {"type": "string"}, "DateTime": {"type": "object", "properties": {"utc": {"type": "string"}, "tz": {"type": "string"}}}}})
}

/// The schema of one argument. `tool` picks the object shapes that depend on it.
fn schema(tool: &str, name: &str, code: &str) -> Value {
    let (base, null) = code.strip_suffix('?').map_or((code, false), |b| (b, true));
    let mut s = match (base, name) {
        ("i", _) => json!({"type": "integer"}),
        ("n", _) => json!({"type": "number"}),
        ("s", _) => json!({"type": "string"}),
        ("b", _) => json!({"type": "boolean"}),
        ("I", _) => id_or_name(),
        ("L", _) => {
            let one = json!({"type": ["string", "integer"]});
            json!({"anyOf": [one, {"type": "array", "items": one}], "description": "a name or id, a list of them, or comma-separated text"})
        }
        ("a", "label_ids") => json!({"type": "array", "items": id_or_name()}),
        ("a", "issues") => json!({"type": "array", "items": {"type": "string"}}),
        ("a", "items") => json!({"type": "array", "items": {"type": "object",
            "properties": {"key": {"type": "string"}, "patch": patch()}, "required": ["key", "patch"]}}),
        ("a", "options") if tool == "raise_decision" => {
            json!({"type": "array", "items": {"type": "object",
            "properties": {"key": {"type": "string"}, "label": {"type": "string"}, "tradeoff": {"type": "string"}},
            "required": ["key", "label"]}})
        }
        ("a", _) => json!({"type": "array", "items": {"type": "object"}}),
        ("o", "patch") => patch(),
        ("o", "overrides") => json!({"type": "object", "properties": issue_fields()}),
        ("o", "due") => due(),
        ("o", "def") => view_def(),
        ("o", "scope") => {
            json!({"type": "object", "description": "{\"Project\": id}, {\"Cycle\": id} or {\"View\": id}",
            "properties": {"Project": id_or_name(), "Cycle": id_or_name(), "View": {"type": "integer"}}})
        }
        ("o", _) => json!({"type": "object"}),
        _ => {
            json!({"type": ["string", "number", "boolean", "array", "object", "null"], "description": "any JSON value; null clears"})
        }
    };
    if null && let Some(t) = s.get_mut("type").filter(|t| t.is_string()) {
        *t = json!([t.take(), "null"]);
    }
    s
}

fn patch() -> Value {
    json!({"type": "object", "description": "IssuePatch; null clears a nullable field", "properties": issue_fields()})
}

fn view_def() -> Value {
    json!({"type": "object", "description": "A ViewDef as list_view_templates shows it",
    "properties": {
        "filter": {"type": ["object", "null"]}, "sorts": {"type": "array", "items": {"type": "object"}},
        "group_by": {"type": ["object", "string", "null"]}, "layout": {"type": "string"},
        "columns": {"type": "array"}, "include_archived": {"type": "boolean"},
        "deferred": {"type": "string"}, "density": {"type": "string"},
        "show_empty_groups": {"type": "boolean"}, "show_sub_issues": {"type": "string"},
        "card_fields": {"type": "array"}, "show_weekends": {"type": "boolean"}, "wrap": {"type": "string"},
    }})
}

/// `inputSchema` of a tool: typed `properties` for each argument it reads, plus `required`.
pub fn input_schema(tool: &str, required: &[&str]) -> Map<String, Value> {
    let props: Map<String, Value> = spec(tool)
        .map(|(n, c)| (n.to_owned(), schema(tool, n, c)))
        .collect();
    let mut m = Map::new();
    m.insert("type".into(), json!("object"));
    m.insert("properties".into(), Value::Object(props));
    m.insert("required".into(), json!(required));
    m
}

/// Clients without the schema send numbers, lists and objects as strings. Turn a string back into what the
/// argument's type asks for; a string that does not parse stays, and the tool reports it.
pub fn coerce(tool: &str, args: &mut Value) {
    let Some(o) = args.as_object_mut() else {
        return;
    };
    for (name, c) in spec(tool) {
        let Some(Value::String(s)) = o.get(name) else {
            continue;
        };
        let parsed: Option<Value> = match c.trim_end_matches('?') {
            "i" | "n" | "b" | "a" | "o" => serde_json::from_str(s.trim()).ok(),
            _ => None,
        };
        let fits = parsed
            .as_ref()
            .is_some_and(|v| match c.trim_end_matches('?') {
                "i" => v.is_i64() || v.is_u64(),
                "n" => v.is_number(),
                "b" => v.is_boolean(),
                "a" => v.is_array(),
                _ => v.is_object(),
            });
        if let (true, Some(v)) = (fits, parsed) {
            o.insert(name.to_owned(), v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coerces_strings_to_the_declared_type() {
        let mut a = json!({"limit": "100", "label_ids": "[\"By AI\"]", "def": "{\"layout\":\"List\"}", "open": "true", "text": "7"});
        coerce("list_issues", &mut a);
        assert_eq!(a["limit"], 100);
        assert_eq!(a["open"], true);
        assert_eq!(a["text"], "7"); // not an argument of list_issues, and a string anyway
        let mut a =
            json!({"label_ids": "[\"By AI\"]", "def": "{\"layout\":\"List\"}", "title": "7"});
        coerce("create_issue", &mut a);
        assert_eq!(a["label_ids"], json!(["By AI"]));
        assert_eq!(a["title"], "7");
        let mut a = json!({"def": "{\"layout\":\"List\"}"});
        coerce("query_view", &mut a);
        assert_eq!(a["def"]["layout"], "List");
    }
}
