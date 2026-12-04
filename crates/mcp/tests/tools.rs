//! Drives the real binary over stdio against a temp database.

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const TOOL_NAMES: &[&str] = &[
    "search_issues",
    "query_view",
    "get_issue",
    "create_issue",
    "update_issue",
    "archive_issue",
    "add_comment",
    "add_relation",
    "remove_relation",
    "list_properties",
    "create_property",
    "rename_property",
    "set_property_applies_to",
    "change_property_kind",
    "delete_property",
    "set_property",
    "list_statuses",
    "create_status",
    "list_projects",
    "list_project_statuses",
    "create_project",
    "create_milestone",
    "list_cycles",
    "create_cycle",
    "list_events",
    "create_event",
    "link_event",
    "list_labels",
    "create_label",
    "list_pins",
    "pin",
    "unpin",
    "update_project",
    "bulk_update",
    "get_history",
    "list_templates",
    "create_template",
    "update_template",
    "delete_template",
    "apply_template",
    "import_csv_plan",
    "import_linear_plan",
    "import_apply",
    "undo",
    "redo",
    "undo_status",
    "workspace_status",
    "workspace_setup",
    "list_view_templates",
    "save_view_as_template",
    "create_view_from_template",
    "reset_view_to_template",
    "delete_view_template",
    "set_points",
    "insights_progress",
    "insights_velocity",
    "list_issues",
    "similar_issues",
    "guide",
    "api_list",
    "api_describe",
    "api_call",
    "attach_image",
    "get_project",
    "defer_issue",
    "wait_issue",
    "repeat_issue",
    "link_issue",
    "list_links",
    "delete_issue",
    "move_issue",
    "list_inbox",
    "process_inbox",
    "set_next_action",
    "create_project_status",
    "label_add",
    "label_remove",
    "list_label_groups",
    "create_label_group",
    "label_group_add",
    "label_group_remove",
    "label_group_exclusive",
    "delete_label_group",
    "update_status",
    "set_cycle",
    "list_comments",
    "edit_comment",
    "list_archive",
    "focus_log",
    "list_next_actions",
    "list_waiting",
    "list_stale",
    "shutdown_state",
    "plan_day",
    "plan_add",
    "metrics",
    "forecast",
    "list_goals",
    "create_goal",
    "link_goal",
    "list_decisions",
    "get_decision",
    "raise_decision",
    "answer_decision",
    "list_features",
];

/// Runs one server session, sending each call only after the previous reply (the server handles
/// requests concurrently). Returns `Ok` for a successful tool result and `Err` for a tool error.
fn session(db: &Path, calls: &[(&str, Value)]) -> Vec<Result<Value, String>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .arg("--db")
        .arg(db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn server");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let mut send = |v: Value| writeln!(stdin, "{v}").expect("write");
    send(
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
    );
    lines.next().expect("init reply").expect("line");
    send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let mut results = Vec::new();
    for (i, (name, args)) in calls.iter().enumerate() {
        send(json!({"jsonrpc":"2.0","id":i + 1,"method":"tools/call",
            "params":{"name":name,"arguments":args}}));
        let v: Value =
            serde_json::from_str(&lines.next().expect("reply").expect("line")).expect("json");
        let text = v["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        results.push(if v["result"]["isError"] == json!(true) {
            Err(text.to_string())
        } else {
            Ok(serde_json::from_str(text).unwrap_or(Value::Null))
        });
    }
    drop(stdin);
    child.wait().expect("exit");
    results
}

fn snapshots(db: &Path) -> Vec<String> {
    let dir = db.parent().expect("parent").join("backups/snapshots");
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    rd.map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect()
}

fn tmp() -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().expect("tempdir");
    let p = d.path().join("t.db");
    (d, p)
}

fn make_issues(n: usize) -> Vec<(&'static str, Value)> {
    (1..=n)
        .map(|i| ("create_issue", json!({"title": format!("t{i}")})))
        .collect()
}

/// The `tools` array of a `tools/list` reply.
fn listed_tools() -> Vec<Value> {
    let (_d, db) = tmp();
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .arg("--db")
        .arg(&db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let msg = "{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"t\",\"version\":\"0\"}}}\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n";
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(msg.as_bytes())
        .expect("write");
    let mut out = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut out)
        .expect("read");
    child.wait().expect("exit");
    let listed = out
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("json"))
        .find(|v| v["id"] == json!(1))
        .expect("tools reply");
    listed["result"]["tools"].as_array().expect("tools").clone()
}

#[test]
fn every_tool_listed() {
    let tools = listed_tools();
    let mut names: Vec<&str> = tools
        .iter()
        .map(|t| t["name"].as_str().expect("name"))
        .collect();
    names.sort_unstable();
    let mut want = TOOL_NAMES.to_vec();
    want.sort_unstable();
    assert_eq!(names, want);
}

/// MIT-824: a client that reads the schema must see each argument's type, or it sends everything as a string.
#[test]
fn every_tool_with_arguments_has_typed_properties() {
    for t in listed_tools() {
        let name = t["name"].as_str().expect("name");
        let props = t["inputSchema"]["properties"].as_object().expect(name);
        // A tool whose description names no `Args` takes none.
        let takes_args = t["description"]
            .as_str()
            .is_some_and(|d| d.contains("Args"));
        assert_eq!(!props.is_empty(), takes_args, "{name}: {props:?}");
        for (k, v) in props {
            assert!(
                v.get("type").is_some() || v.get("anyOf").is_some(),
                "{name}.{k}: {v}"
            );
        }
        for r in t["inputSchema"]["required"].as_array().expect("required") {
            assert!(
                props.contains_key(r.as_str().expect("str")),
                "{name}: required {r} has no property"
            );
        }
    }
}

/// MIT-824: the calls of a client that has no schema, so every value is a string.
#[test]
fn string_typed_arguments_are_accepted() {
    let (_d, db) = tmp();
    let def = serde_json::to_string(&taskapp_core::ViewDef::default()).expect("def");
    let r = session(
        &db,
        &[
            ("create_project", json!({"slug": "cairn", "name": "Cairn"})),
            ("create_label", json!({"name": "By AI", "color": "#888888"})),
            (
                "create_issue",
                json!({"title": "a", "project_id": "Cairn", "label_ids": "[\"By AI\"]", "priority": "2"}),
            ),
            ("search_issues", json!({"text": "a", "limit": "100"})),
            (
                "list_issues",
                json!({"project": "Cairn", "label": "By AI", "limit": "100"}),
            ),
            ("query_view", json!({"def": def})),
            ("set_points", json!({"key": "ABC-1", "points": "3"})),
            (
                "update_issue",
                json!({"key": "ABC-1", "patch": "{\"priority\":3}"}),
            ),
        ],
    );
    for (i, x) in r.iter().enumerate() {
        assert!(x.is_ok(), "call {i}: {x:?}");
    }
    let made = r[2].as_ref().expect("create");
    assert_eq!(
        (made["priority"].as_i64(), made["project_id"].as_i64()),
        (Some(2), Some(1))
    );
    assert_eq!(made["label_ids"], json!([1]));
    assert_eq!(
        r[4].as_ref().expect("list").as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn create_issue_with_migration_timestamps() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            (
                "create_property",
                json!({"key":"linear_id","name":"Linear id","kind":"Text"}),
            ),
            (
                "create_issue",
                json!({"title":"old","created_at":"2020-01-02T03:04:05Z",
            "completed_at":"2020-02-03T00:00:00Z","properties":{"linear_id":"LIN-9"},"migration":true}),
            ),
            ("get_history", json!({"key":"ABC-1"})),
        ],
    );
    let issue = r[1].as_ref().expect("create");
    assert_eq!(issue["created_at"], "2020-01-02T03:04:05Z");
    assert_eq!(issue["completed_at"], "2020-02-03T00:00:00Z");
    assert_eq!(issue["properties"]["linear_id"], "LIN-9");
    assert_eq!(r[2].as_ref().expect("history")[0]["source"], "Migration");
}

#[test]
fn bulk_update_over_10_snapshots_first() {
    let (_d, db) = tmp();
    let mut calls = make_issues(11);
    let items: Vec<Value> = (1..=11)
        .map(|i| json!({"key":format!("ABC-{i}"),"patch":{"priority":2}}))
        .collect();
    calls.push(("bulk_update", json!({"items": items})));
    let r = session(&db, &calls);
    assert_eq!(r[11].as_ref().expect("bulk")["updated"], 11);
    let s = snapshots(&db);
    assert!(s.len() == 1 && s[0].contains("bulk-update"), "{s:?}");
}

#[test]
fn bulk_update_of_10_takes_no_snapshot() {
    let (_d, db) = tmp();
    let mut calls = make_issues(10);
    let items: Vec<Value> = (1..=10)
        .map(|i| json!({"key":format!("ABC-{i}"),"patch":{"priority":2}}))
        .collect();
    calls.push(("bulk_update", json!({"items": items})));
    session(&db, &calls);
    assert_eq!(snapshots(&db), Vec::<String>::new());
}

#[test]
fn bulk_update_with_unknown_key_applies_nothing_but_snapshots() {
    let (_d, db) = tmp();
    let mut calls = make_issues(11);
    let mut items: Vec<Value> = (1..=10)
        .map(|i| json!({"key":format!("ABC-{i}"),"patch":{"priority":2}}))
        .collect();
    items.push(json!({"key":"ABC-999","patch":{"priority":2}}));
    calls.push(("bulk_update", json!({"items": items})));
    calls.push(("get_issue", json!({"key":"ABC-1"})));
    let r = session(&db, &calls);
    assert!(r[11].is_err());
    assert_eq!(r[12].as_ref().expect("get")["issue"]["priority"], 0);
    assert_eq!(snapshots(&db).len(), 1);
}

#[test]
fn delete_property_snapshots_first() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            (
                "create_property",
                json!({"key":"p","name":"P","kind":"Text"}),
            ),
            ("delete_property", json!({"key":"p"})),
        ],
    );
    assert!(r[1].is_ok());
    let s = snapshots(&db);
    assert!(s.len() == 1 && s[0].contains("delete-property"), "{s:?}");
}

#[test]
fn unknown_property_snapshots_nothing_and_errors() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("delete_property", json!({"key":"nope"})),
            (
                "change_property_kind",
                json!({"key":"nope","kind":"Number"}),
            ),
        ],
    );
    assert!(r[0].is_err() && r[1].is_err());
    assert_eq!(snapshots(&db), Vec::<String>::new());
}

#[test]
fn change_property_kind_snapshots_first() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            (
                "create_property",
                json!({"key":"p","name":"P","kind":"Text"}),
            ),
            ("change_property_kind", json!({"key":"p","kind":"Url"})),
        ],
    );
    assert!(r[1].is_ok(), "{:?}", r[1]);
    assert!(
        snapshots(&db)
            .iter()
            .any(|n| n.contains("change-property-kind"))
    );
}

#[test]
fn writes_record_agent_source() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title":"a"})),
            ("update_issue", json!({"key":"ABC-1","patch":{"title":"b"}})),
            ("get_history", json!({"key":"ABC-1"})),
        ],
    );
    let log = r[2]
        .as_ref()
        .expect("history")
        .as_array()
        .expect("array")
        .clone();
    assert!(log.len() >= 3);
    assert!(log.iter().all(|c| c["source"] == "Agent"), "{log:?}");
}

#[test]
fn points_and_progress_tools() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_project", json!({"slug": "p", "name": "P"})),
            ("create_issue", json!({"title": "ABC a", "project_id": 1})),
            ("set_points", json!({"key": "ABC-1", "points": 5})),
            ("set_points", json!({"key": "ABC-1", "points": 0.25})),
            (
                "insights_progress",
                json!({"scope": {"Project": 1}, "measure": "points", "from": "2026-01-01", "to": "2026-01-01"}),
            ),
            (
                "insights_velocity",
                json!({"scope": {"Project": 1}, "measure": "count", "periods": 2}),
            ),
            ("set_points", json!({"key": "ABC-1", "points": null})),
        ],
    );
    assert_eq!(r[2].as_ref().expect("set")["points"], 5.0);
    assert!(
        r[3].as_ref().is_err_and(|e| e.contains("invalid")),
        "{:?}",
        r[3]
    );
    assert_eq!(
        r[4].as_ref().expect("progress")["days"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        // Weeks before the first issue are dropped.
        r[5].as_ref().expect("velocity").as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(r[6].as_ref().expect("cleared")["points"], Value::Null);
}

#[test]
fn errors_are_tool_errors_not_crashes() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("get_issue", json!({})),
            ("get_issue", json!({"key":"ABC-404"})),
            ("create_issue", json!({"title":""})),
            ("no_such_tool", json!({})),
            ("create_issue", json!({"title":"still alive"})),
        ],
    );
    assert!(
        r[0].as_ref()
            .expect_err("missing")
            .contains("missing required argument `key`")
    );
    assert!(r[1].is_err() && r[2].is_err() && r[3].is_err());
    assert!(r[4].is_ok());
}

#[test]
fn db_flag_is_used_and_home_is_untouched() {
    let (_d, db) = tmp();
    let home = tempfile::tempdir().expect("home");
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .env("HOME", home.path())
        .arg("--db")
        .arg(&db)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .expect("spawn");
    child.wait().expect("exit");
    assert!(db.exists());
    assert_eq!(std::fs::read_dir(home.path()).expect("dir").count(), 0);
}

#[test]
fn bulk_update_failing_item_leaves_earlier_items_unchanged() {
    let (_d, db) = tmp();
    let mut calls = make_issues(7);
    // Priority 9 passes argument parsing and is rejected by core on the 7th item.
    let items: Vec<Value> = (1..=7)
        .map(|i| json!({"key":format!("ABC-{i}"),"patch":{"priority": if i == 7 { 9 } else { 2 }}}))
        .collect();
    calls.push(("bulk_update", json!({"items": items})));
    calls.push(("get_issue", json!({"key":"ABC-1"})));
    let r = session(&db, &calls);
    assert!(r[7].is_err());
    assert_eq!(r[8].as_ref().expect("get")["issue"]["priority"], 0);
}

#[test]
fn failed_snapshot_aborts_delete_property() {
    let (_d, db) = tmp();
    // A file named `backups` makes the snapshot directory impossible to create.
    std::fs::write(db.parent().expect("parent").join("backups"), "not a dir").expect("block");
    let r = session(
        &db,
        &[
            (
                "create_property",
                json!({"key":"p","name":"P","kind":"Text"}),
            ),
            ("delete_property", json!({"key":"p"})),
            ("list_properties", json!({})),
        ],
    );
    assert!(r[1].is_err(), "{:?}", r[1]);
    assert!(r[2].as_ref().expect("list").to_string().contains("\"p\""));
}

#[test]
fn import_plan_writes_nothing_until_apply() {
    let (_d, db) = tmp();
    let issue = json!({"external_id":"csv:x","title":"Imported","description":"","status":null,"priority":0,
        "project":null,"labels":[],"start_date":null,"due_date":null,"estimate_minutes":null,
        "properties":{},"parent":null,"cycle":null});
    let r = session(
        &db,
        &[
            ("import_csv_plan", json!({"csv":"Title\nOne\n"})),
            ("search_issues", json!({"text":"One"})),
            (
                "import_apply",
                json!({"plan":{"source":"csv","issues":[issue]}}),
            ),
            ("search_issues", json!({"text":"Imported"})),
        ],
    );
    assert_eq!(r[0].as_ref().expect("plan")["issues"][0]["title"], "One");
    assert_eq!(r[1].as_ref().expect("search"), &json!([]));
    assert_eq!(r[2].as_ref().expect("apply")["created"], 1);
    assert_eq!(r[3].as_ref().expect("search")[0]["title"], "Imported");
}

#[test]
fn an_agent_edit_and_a_bulk_update_are_each_one_undoable_step() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title":"ABC a"})),
            ("create_issue", json!({"title":"ABC b"})),
            (
                "update_issue",
                json!({"key":"ABC-1","patch":{"title":"ABC x"}}),
            ),
            (
                "bulk_update",
                json!({"items":[
                    {"key":"ABC-1","patch":{"priority":2}},
                    {"key":"ABC-2","patch":{"priority":2}}]}),
            ),
            ("undo", json!({})),
            ("get_issue", json!({"key":"ABC-2"})),
            ("undo", json!({})),
            ("get_issue", json!({"key":"ABC-1"})),
            ("undo_status", json!({})),
        ],
    );
    assert_eq!(
        r[5].as_ref().expect("get")["issue"]["priority"],
        0,
        "{:?}",
        r[5]
    );
    assert_eq!(
        r[7].as_ref().expect("get")["issue"]["title"],
        "ABC a",
        "{:?}",
        r[7]
    );
    assert_eq!(r[8].as_ref().expect("status")["redo"], "update_issue");
}

#[test]
fn workspace_setup_then_status() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("workspace_status", json!({})),
            ("workspace_setup", json!({"name":"Cairn","key":"XY"})),
            ("workspace_status", json!({})),
        ],
    );
    assert_eq!(r[0].as_ref().expect("status")["setup_done"], false);
    assert_eq!(r[1].as_ref().expect("setup")["key"], "XY");
    assert_eq!(r[2].as_ref().expect("status")["name"], "Cairn");
}

#[test]
fn view_templates_round_trip() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            (
                "save_view_as_template",
                json!({"view_id": 1, "name": "ABC t"}),
            ),
            ("create_view_from_template", json!({"template_id": 1})),
            ("reset_view_to_template", json!({"view_id": 4})),
            ("list_view_templates", json!({})),
            ("delete_view_template", json!({"id": 1})),
        ],
    );
    let t = r[0].as_ref().expect("saved");
    assert_eq!(t["name"], "ABC t");
    let v = r[1].as_ref().expect("created");
    assert_eq!(
        (v["name"].as_str(), v["template_id"].as_i64()),
        (Some("ABC t"), Some(1))
    );
    assert!(
        r[2].is_ok()
            && r[3]
                .as_ref()
                .expect("list")
                .as_array()
                .is_some_and(|a| a.len() == 1)
    );
    assert_eq!(r[4].as_ref().expect("deleted")["deleted"], true);
}

#[test]
fn events_are_created_linked_and_listed() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title": "A"})),
            (
                "create_event",
                json!({"title": "Demo", "starts_at": "2026-12-10T09:00:00", "place": "Room 4"}),
            ),
            ("link_event", json!({"id": 1, "key": "ABC-1"})),
            (
                "list_events",
                json!({"from": "2026-12-10", "to": "2026-12-10"}),
            ),
            ("list_events", json!({"from": "2026-12-11"})),
        ],
    );
    assert_eq!(r[1].as_ref().expect("created")["place"], "Room 4");
    assert!(r[2].is_ok(), "{:?}", r[2]);
    assert_eq!(r[3].as_ref().expect("listed")[0]["issue_ids"], json!([1]));
    assert_eq!(r[4].as_ref().expect("listed"), &json!([]));
}

#[test]
fn unknown_argument_names_are_rejected_not_ignored() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title":"x","bogus":1})),
            ("create_issue", json!({"title":"y","migration":true})),
            ("update_issue", json!({"key":"ABC-1","patch":{"prioriy":3}})),
            (
                "bulk_update",
                json!({"items":[{"key":"ABC-1","patch":{"status":"Done"}}]}),
            ),
            (
                "update_issue",
                json!({"key":"ABC-1","patch":{"priority":3},"migration":true}),
            ),
            ("add_comment", json!({"key":"ABC-1","body":"  "})),
        ],
    );
    let err = |i: usize, name: &str| {
        let e = r[i].as_ref().expect_err("must be rejected");
        assert!(e.contains(name), "{e}");
    };
    err(0, "bogus");
    r[1].as_ref().expect("migration is a known argument");
    err(2, "prioriy");
    err(3, "status");
    assert_eq!(r[4].as_ref().expect("valid patch")["priority"], 3);
    err(5, "comment body is empty");
}

#[test]
fn instructions_name_the_one_tool_that_reaches_the_network() {
    let (_d, db) = tmp();
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .arg("--db")
        .arg(&db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let msg = "{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"t\",\"version\":\"0\"}}}\n";
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(msg.as_bytes())
        .expect("write");
    let mut out = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut out)
        .expect("read");
    child.wait().expect("exit");
    let v: Value = serde_json::from_str(out.lines().next().expect("reply")).expect("json");
    let text = v["result"]["instructions"].as_str().expect("instructions");
    assert!(!text.contains("Never touches"), "{text}");
    assert!(text.contains("import_linear_plan"), "{text}");
}

#[test]
fn unknown_argument_names_are_refused() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title": "A"})),
            ("create_issue", json!({"title": "B", "bogus": 1})),
            (
                "update_issue",
                json!({"key": "ABC-1", "patch": {"bogus": 1}}),
            ),
            ("search_issues", json!({"text": "A", "bogus": 1})),
            ("list_statuses", json!({"bogus": 1})),
        ],
    );
    assert!(r[0].is_ok());
    for (i, call) in r.iter().enumerate().skip(1) {
        assert!(call.is_err(), "call {i} accepted an unknown name: {call:?}");
    }
}

#[test]
fn tool_errors_share_one_prefix_form() {
    let (_d, db) = tmp();
    let r = session(&db, &[("create_issue", json!({"title": ""}))]);
    assert_eq!(
        r[0].as_ref().expect_err("empty title"),
        "invalid: title is empty"
    );
}

#[test]
fn pin_refuses_an_issue_that_does_not_exist() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[("pin", json!({"kind": "Issue", "target": "ABC-99"}))],
    );
    assert!(
        r[0].as_ref().is_err_and(|e| e.starts_with("not found")),
        "{:?}",
        r[0]
    );
}

#[test]
fn project_status_priority_labels_and_properties_through_tools() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_project", json!({"slug": "p", "name": "P"})),
            ("list_project_statuses", json!({})),
            (
                "create_property",
                json!({"key": "sponsor", "name": "Sponsor", "kind": "Text", "applies_to": "Projects"}),
            ),
            ("create_label", json!({"name": "ops", "color": "red"})),
            (
                "update_project",
                json!({"id": 1, "status_id": 2, "priority": 3, "label_ids": [1], "properties": {"sponsor": "sam"}}),
            ),
            ("update_project", json!({"id": 1, "priority": 9})),
        ],
    );
    assert_eq!(
        r[1].as_ref().expect("statuses").as_array().map(Vec::len),
        Some(5)
    );
    assert_eq!(r[2].as_ref().expect("property")["applies_to"], "Projects");
    let p = r[4].as_ref().expect("update");
    assert_eq!((&p["status_id"], &p["priority"]), (&json!(2), &json!(3)));
    assert_eq!(p["label_ids"], json!([1]));
    assert_eq!(p["properties"]["sponsor"], "sam");
    assert!(r[5].is_err(), "{:?}", r[5]);
}

#[test]
fn get_issue_returns_pasted_images() {
    let (_d, db) = tmp();
    let png = b"\x89PNG\r\n\x1a\nfake".to_vec();
    let jpg = b"\xff\xd8\xff\xe0fake".to_vec();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let d = taskapp_core::Db::open(&db).await.expect("open");
        taskapp_core::attachments::add(&d, &png, "image/png")
            .await
            .expect("png");
        taskapp_core::attachments::add(&d, &jpg, "image/jpeg")
            .await
            .expect("jpg");
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .arg("--db")
        .arg(&db)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let calls = [
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{
            "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"create_issue",
            "arguments":{"title":"shot","description":"![a](attachment:1) ![gone](attachment:99) ![again](attachment:1)"}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add_comment",
            "arguments":{"key":"ABC-1","body":"see ![b](attachment:2)"}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_issue","arguments":{"key":"ABC-1"}}}),
    ];
    let mut stdin = child.stdin.take().expect("stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let mut reply = None;
    for c in calls {
        writeln!(stdin, "{c}").expect("write");
        if c.get("id").is_some() {
            let v: Value =
                serde_json::from_str(&lines.next().expect("reply").expect("line")).expect("json");
            reply = Some(v);
        }
    }
    drop(stdin);
    child.wait().expect("exit");
    let content = reply.expect("reply")["result"]["content"].clone();
    let b64 = |b: &[u8]| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b);
    assert_eq!(content[0]["type"], "text");
    assert_eq!(
        content[1],
        json!({"type":"image","data":b64(&png),"mimeType":"image/png"})
    );
    assert_eq!(
        content[2],
        json!({"type":"image","data":b64(&jpg),"mimeType":"image/jpeg"})
    );
    assert_eq!(content.as_array().expect("array").len(), 3);
}
