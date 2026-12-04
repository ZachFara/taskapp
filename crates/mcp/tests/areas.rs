//! The everyday and the planning tools, through the real binary against a temp database.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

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
    lines.next().expect("init").expect("line");
    send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let mut out = Vec::new();
    for (i, (name, args)) in calls.iter().enumerate() {
        send(
            json!({"jsonrpc":"2.0","id":i + 1,"method":"tools/call","params":{"name":name,"arguments":args}}),
        );
        let v: Value =
            serde_json::from_str(&lines.next().expect("reply").expect("line")).expect("json");
        let r = &v["result"];
        let text = r["content"][0]["text"].as_str().unwrap_or_default();
        out.push(if r["isError"] == json!(true) {
            Err(text.to_string())
        } else {
            Ok(serde_json::from_str(text).unwrap_or(Value::Null))
        });
    }
    drop(stdin);
    child.wait().expect("exit");
    out
}

fn run(calls: &[(&str, Value)]) -> Vec<Result<Value, String>> {
    let d = tempfile::tempdir().expect("tempdir");
    session(&d.path().join("t.db"), calls)
}

fn ok(r: &[Result<Value, String>], i: usize) -> &Value {
    r[i].as_ref()
        .unwrap_or_else(|e| panic!("call {i} failed: {e}"))
}

#[test]
fn everyday_tools_take_names_and_each_write_undoes() {
    let r = run(&[
        ("create_project", json!({"slug":"cairn","name":"Cairn"})),
        ("create_label", json!({"name":"By AI","color":"blue"})),
        ("create_issue", json!({"title":"one"})),
        ("create_issue", json!({"title":"two"})),
        ("defer_issue", json!({"key":"ABC-1","until":"2099-01-01"})),
        (
            "wait_issue",
            json!({"key":"ABC-1","on":"Sam","until":"2099-02-01"}),
        ),
        ("repeat_issue", json!({"key":"ABC-1","rule":"every monday"})),
        (
            "link_issue",
            json!({"key":"ABC-1","url":"https://example.com/x","kind":"doc"}),
        ),
        ("list_links", json!({"key":"ABC-1"})),
        ("move_issue", json!({"key":"ABC-1","project":"CAIRN"})),
        ("label_add", json!({"key":"ABC-1","label":"by ai"})),
        ("create_label_group", json!({"name":"Who","exclusive":true})),
        ("label_group_add", json!({"group":"who","label":"By AI"})),
        ("label_remove", json!({"key":"ABC-1","label":"By AI"})),
        ("add_comment", json!({"key":"ABC-1","body":"first"})),
        ("edit_comment", json!({"comment_id":1,"body":"second"})),
        ("list_comments", json!({"key":"ABC-1"})),
        ("pin", json!({"kind":"Project","target":"Cairn"})),
        ("unpin", json!({"kind":"Project","target":"cairn"})),
    ]);
    let one = ok(&r, 5);
    assert_eq!(one["waiting_on"], "Sam");
    assert_eq!(ok(&r, 4)["hidden_until"], "2099-01-01");
    assert_eq!(ok(&r, 6)["repeat"], "every 1 week on mon from due");
    assert_eq!(ok(&r, 8)[0]["kind"], "doc");
    assert_eq!(ok(&r, 9)["project_id"], ok(&r, 0)["id"]);
    assert_eq!(ok(&r, 10)["label_ids"], json!([ok(&r, 1)["id"]]));
    assert_eq!(ok(&r, 16)[0]["body"], "second");
    assert_eq!(ok(&r, 16)[0]["author"], "AI");
    assert!(ok(&r, 17)["id"].is_number() && ok(&r, 18)["ok"] == true);
}

#[test]
fn inbox_next_action_and_delete_undo() {
    let r = run(&[
        ("create_project", json!({"slug":"cairn","name":"Cairn"})),
        ("create_issue", json!({"title":"one"})),
        ("create_issue", json!({"title":"two"})),
        ("list_inbox", json!({})),
        (
            "process_inbox",
            json!({"key":"ABC-2","next":"Cairn","as_next_action":true}),
        ),
        ("list_next_actions", json!({})),
        ("delete_issue", json!({"key":"ABC-2"})),
        ("delete_issue", json!({"key":"ABC-2","yes":true})),
        ("get_issue", json!({"key":"ABC-2"})),
        ("undo", json!({})),
        ("get_issue", json!({"key":"ABC-2"})),
        ("list_archive", json!({})),
    ]);
    assert_eq!(ok(&r, 3)["total"], 2);
    assert!(ok(&r, 5).to_string().contains("ABC-2"), "{:?}", r[5]);
    assert!(
        r[6].as_ref().expect_err("needs yes").contains("yes"),
        "{:?}",
        r[6]
    );
    assert!(r[8].is_err(), "deleted");
    assert_eq!(
        ok(&r, 10)["issue"]["key"],
        "ABC-2",
        "undo restores the delete"
    );
}

#[test]
fn settings_tools_change_statuses_cycles_and_project_statuses() {
    let r = run(&[
        (
            "create_cycle",
            json!({"start_date":"2026-12-01","end_date":"2026-12-14","name":"Sprint 1"}),
        ),
        (
            "set_cycle",
            json!({"cycle":"sprint 1","goal":"ship","goal_met":"yes","rating":4}),
        ),
        (
            "update_status",
            json!({"name":"in progress","definition":"being worked","nudge_days":3}),
        ),
        (
            "create_project_status",
            json!({"name":"Parked","category":"Paused","color":"gray"}),
        ),
        ("set_cycle", json!({"cycle":"nope"})),
    ]);
    assert_eq!(ok(&r, 1)["goal_met"], true);
    assert_eq!(ok(&r, 2)["nudge_days"], 3);
    assert!(r[3].is_ok(), "{:?}", r[3]);
    assert!(
        r[4].as_ref().expect_err("unknown").starts_with("not found"),
        "{:?}",
        r[4]
    );
}

#[test]
fn planning_tools_read_and_write() {
    let r = run(&[
        ("create_project", json!({"slug":"cairn","name":"Cairn"})),
        ("create_issue", json!({"title":"plan me"})),
        (
            "plan_add",
            json!({"key":"ABC-1","at":"09:30","for":"1h30m","date":"2026-12-05"}),
        ),
        ("plan_day", json!({"date":"2026-12-05"})),
        ("create_goal", json!({"title":"Ship","quarter":"2026-Q4"})),
        ("link_goal", json!({"project":"cairn","goal":1})),
        ("list_goals", json!({})),
        (
            "raise_decision",
            json!({"question":"Which?","options":[{"key":"a","label":"A","tradeoff":"fast"}],"recommend":"a","issues":["ABC-1"]}),
        ),
        ("list_decisions", json!({})),
        ("answer_decision", json!({"id":1,"option":"a"})),
        ("get_decision", json!({"id":1})),
        (
            "metrics",
            json!({"range":"2026-12-01..2026-12-07","project":"Cairn"}),
        ),
        ("forecast", json!({"project":"Cairn"})),
        ("focus_log", json!({"range":"week"})),
        ("list_waiting", json!({})),
        ("list_stale", json!({})),
        ("shutdown_state", json!({})),
        ("list_features", json!({})),
        ("list_next_actions", json!({})),
        ("plan_add", json!({"key":"ABC-1","at":"9am","for":"1h"})),
    ]);
    assert_eq!(ok(&r, 3)["planned_minutes"], 90);
    assert_eq!(ok(&r, 3)["blocks"][0]["issues"][0]["key"], "ABC-1");
    assert_eq!(ok(&r, 6)[0]["progress"], json!([0, 0]));
    assert_eq!(ok(&r, 6)[0]["project_ids"], json!([ok(&r, 0)["id"]]));
    assert_eq!(ok(&r, 8).as_array().map(Vec::len), Some(1));
    assert_eq!(ok(&r, 10)["status"], "answered");
    assert!(ok(&r, 11)["buckets"].is_array() && ok(&r, 12)["open"].is_number());
    assert_eq!(ok(&r, 13)["total_minutes"], 0);
    for i in [14, 15, 16, 17, 18] {
        ok(&r, i);
    }
    assert!(
        r[19].as_ref().expect_err("bad time").contains("HH:MM"),
        "{:?}",
        r[19]
    );
}

#[test]
fn undo_takes_back_the_ais_step_not_the_owners_newer_one() {
    use taskapp_core::{ChangeSource, Db, IssuePatch, history, issues};
    let d = tempfile::tempdir().expect("tempdir");
    let db = d.path().join("t.db");
    session(
        &db,
        &[
            ("create_issue", json!({"title":"one"})),
            (
                "update_issue",
                json!({"key":"ABC-1","patch":{"title":"AI renamed"}}),
            ),
        ],
    );
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async {
        let db = Db::open(&db).await.expect("open");
        let id = issues::get_by_key(&db, "ABC-1").await.expect("issue").id;
        let patch = IssuePatch {
            description: Some("owner notes".into()),
            ..IssuePatch::default()
        };
        history::step(
            "Owner edits",
            issues::update(&db, id, patch, ChangeSource::Ui),
        )
        .await
        .expect("owner step");
    });
    let r = session(
        &db,
        &[("undo", json!({})), ("get_issue", json!({"key":"ABC-1"}))],
    );
    let issue = &ok(&r, 1)["issue"];
    assert_eq!(issue["title"], "one", "the AI's rename is undone");
    assert_eq!(
        issue["description"], "owner notes",
        "the owner's edit stays"
    );
}

#[test]
fn api_call_leaves_the_owners_marker_asks_yes_to_delete_and_backs_up_only_home() {
    let elsewhere = tempfile::tempdir().expect("tempdir");
    let away = elsewhere.path().to_string_lossy().into_owned();
    let r = run(&[
        ("create_issue", json!({"title":"one"})),
        (
            "api_call",
            json!({"name":"history_mark_seen","args":{"at":"2099-01-01T00:00:00Z"}}),
        ),
        (
            "api_call",
            json!({"name":"issues_delete","args":{"ids":[1]}}),
        ),
        (
            "api_call",
            json!({"name":"issues_delete","args":{"ids":[1],"yes":true}}),
        ),
        (
            "api_call",
            json!({"name":"backup_snapshot","args":{"dir":away,"reason":"x"}}),
        ),
        (
            "api_call",
            json!({"name":"backup_snapshot","args":{"reason":"x"}}),
        ),
        (
            "api_call",
            json!({"name":"settings_get","args":{"key":"timezone"}}),
        ),
    ]);
    let seen = r[1].as_ref().expect_err("owner's marker");
    assert!(seen.contains("owner"), "{seen}");
    let no_yes = r[2].as_ref().expect_err("needs yes");
    assert!(no_yes.contains("yes"), "{no_yes}");
    assert_eq!(ok(&r, 3), &json!(1));
    assert!(r[4].is_err(), "another directory: {:?}", r[4]);
    assert_eq!(
        std::fs::read_dir(elsewhere.path()).expect("dir").count(),
        0,
        "nothing written elsewhere"
    );
    assert!(
        ok(&r, 5).as_str().is_some_and(|p| p.ends_with("-x.db")),
        "{:?}",
        r[5]
    );
    assert!(r[6].is_ok(), "settings stay reachable");
}
