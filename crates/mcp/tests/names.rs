//! Names in place of ids, issue lists, the whole operation table and images, through the real binary.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

/// A 1x1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// One server session; each reply is the whole `result` object.
fn raw(db: &Path, calls: &[(&str, Value)]) -> (Value, Vec<Value>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_taskapp-mcp"))
        .arg("--db")
        .arg(db)
        .env_remove("TASKAPP_AGENT")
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
    let init: Value =
        serde_json::from_str(&lines.next().expect("init").expect("line")).expect("json");
    send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    let mut out = Vec::new();
    for (i, (name, args)) in calls.iter().enumerate() {
        send(json!({"jsonrpc":"2.0","id":i + 1,"method":"tools/call",
            "params":{"name":name,"arguments":args}}));
        let v: Value =
            serde_json::from_str(&lines.next().expect("reply").expect("line")).expect("json");
        out.push(v["result"].clone());
    }
    drop(stdin);
    child.wait().expect("exit");
    (init, out)
}

fn session(db: &Path, calls: &[(&str, Value)]) -> Vec<Result<Value, String>> {
    raw(db, calls)
        .1
        .into_iter()
        .map(|r| {
            let text = r["content"][0]["text"].as_str().unwrap_or_default();
            if r["isError"] == json!(true) {
                Err(text.to_string())
            } else {
                Ok(serde_json::from_str(text).unwrap_or(Value::Null))
            }
        })
        .collect()
}

fn tmp() -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().expect("tempdir");
    let p = d.path().join("t.db");
    (d, p)
}

fn setup() -> Vec<(&'static str, Value)> {
    vec![
        ("create_project", json!({"slug":"cairn","name":"Cairn"})),
        ("create_label", json!({"name":"By AI","color":"blue"})),
        (
            "create_cycle",
            json!({"start_date":"2026-12-01","end_date":"2026-12-14","name":"Sprint 1"}),
        ),
    ]
}

#[test]
fn every_id_argument_takes_a_name() {
    let (_d, db) = tmp();
    let mut calls = setup();
    calls.extend([
        (
            "create_milestone",
            json!({"project_id":"CAIRN","name":"Beta"}),
        ),
        (
            "create_property",
            json!({"key":"effort","name":"Effort","kind":"Text"}),
        ),
        (
            "create_issue",
            json!({"title":"one","project_id":"cairn","status_id":"todo",
            "label_ids":["by ai"],"cycle_id":"sprint 1","milestone_id":"beta"}),
        ),
        (
            "update_issue",
            json!({"key":"ABC-1","patch":{"status_id":"In Progress"}}),
        ),
        (
            "set_property",
            json!({"key":"ABC-1","property":"effort","value":"S"}),
        ),
        ("rename_property", json!({"key":"EFFORT","new_name":"Size"})),
        (
            "update_project",
            json!({"id":"Cairn","status_id":"paused","label_ids":["By AI"]}),
        ),
        ("get_issue", json!({"key":"ABC-1"})),
    ]);
    let r = session(&db, &calls);
    let made = r[5].as_ref().expect("create by names");
    let (project, label, cycle) = (
        r[0].as_ref().expect("ok")["id"].clone(),
        r[1].as_ref().expect("ok")["id"].clone(),
        r[2].as_ref().expect("ok")["id"].clone(),
    );
    assert_eq!(made["project_id"], project);
    assert_eq!(made["label_ids"], json!([label]));
    assert_eq!(made["cycle_id"], cycle);
    assert_eq!(made["milestone_id"], r[3].as_ref().expect("ok")["id"]);
    assert!(r[6].is_ok(), "{:?}", r[6]);
    assert!(r[7].is_ok(), "{:?}", r[7]);
    assert!(r[8].is_ok(), "{:?}", r[8]);
    let p = r[9].as_ref().expect("project by name");
    assert_eq!(p["label_ids"], json!([label]));
    let got = r[10].as_ref().expect("get");
    assert_eq!(got["issue"]["properties"]["effort"], "S");
    assert_ne!(got["issue"]["status_id"], made["status_id"]);
}

#[test]
fn an_unknown_name_names_itself_and_the_close_ones() {
    let (_d, db) = tmp();
    let mut calls = setup();
    calls.extend([
        ("create_issue", json!({"title":"x","project_id":"Cairnn"})),
        (
            "create_issue",
            json!({"title":"x","label_ids":["Nothing like it"]}),
        ),
        ("list_issues", json!({})),
    ]);
    let r = session(&db, &calls);
    assert_eq!(r[3], Err("not found: project Cairnn; close: Cairn".into()));
    assert_eq!(r[4], Err("not found: label Nothing like it".into()));
    // Nothing was written by the failed calls.
    assert_eq!(r[5], Ok(json!([])));
}

#[test]
fn list_issues_filters_like_the_cli() {
    let (_d, db) = tmp();
    let mut calls = setup();
    calls.extend([
        (
            "create_issue",
            json!({"title":"open one","project_id":"Cairn","label_ids":["By AI"],"priority":2}),
        ),
        (
            "create_issue",
            json!({"title":"done one","project_id":"Cairn","status_id":"Done"}),
        ),
        ("create_issue", json!({"title":"elsewhere"})),
        ("list_issues", json!({"project":"cairn","open":true})),
        (
            "list_issues",
            json!({"not_status":"Done,Canceled","label":"By AI"}),
        ),
        (
            "list_issues",
            json!({"project":["Cairn"],"sort":"created","limit":1}),
        ),
        ("list_issues", json!({"priority":"high"})),
        (
            "similar_issues",
            json!({"text":"open one","project":"Cairn"}),
        ),
        ("list_issues", json!({"status":"Doen"})),
    ]);
    let r = session(&db, &calls);
    let keys = |i: usize| -> Vec<Value> {
        r[i].as_ref()
            .expect("list")
            .as_array()
            .expect("ok")
            .iter()
            .map(|x| x["key"].clone())
            .collect()
    };
    assert_eq!(keys(6), vec![json!("ABC-1")]);
    let row = &r[6].as_ref().expect("ok")[0];
    assert_eq!(row["project"], "Cairn");
    assert_eq!(row["labels"], json!(["By AI"]));
    assert_eq!(row["priority"], "High");
    assert_eq!(keys(7), vec![json!("ABC-1")]);
    assert_eq!(keys(8), vec![json!("ABC-2")]);
    assert_eq!(keys(9), vec![json!("ABC-1")]);
    assert_eq!(keys(10), vec![json!("ABC-1")]);
    assert_eq!(r[10].as_ref().expect("ok")[0]["title"], "open one");
    assert_eq!(r[11], Err("not found: status Doen; close: Done".into()));
}

#[test]
fn a_key_with_another_prefix_is_refused() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("create_issue", json!({"title":"real"})),
            ("get_issue", json!({"key":"NOPE-1"})),
            (
                "update_issue",
                json!({"key":"FOO-1","patch":{"title":"edited"}}),
            ),
            ("get_issue", json!({"key":"abc-1"})),
        ],
    );
    let err = r[1].as_ref().expect_err("wrong prefix");
    assert!(err.contains("NOPE-1") && err.contains("ABC-"), "{err}");
    assert!(r[2].is_err());
    assert_eq!(r[3].as_ref().expect("ok")["issue"]["title"], "real");
}

#[test]
fn api_tools_reach_the_whole_table_as_one_agent_step() {
    let (_d, db) = tmp();
    let r = session(
        &db,
        &[
            ("api_list", json!({})),
            ("api_describe", json!({"name":"issues_create"})),
            (
                "api_call",
                json!({"name":"issues_create","args":{"input":{"title":"via api"}}}),
            ),
            ("get_history", json!({"key":"ABC-1"})),
            ("undo_status", json!({})),
            ("api_call", json!({"name":"no_such_op","args":{}})),
            (
                "api_call",
                json!({"name":"issues_create","args":{"input":{"title":"x"},"extra":1}}),
            ),
        ],
    );
    let names = r[0].as_ref().expect("list");
    assert!(names.as_array().expect("ok").len() > 100);
    assert!(
        names
            .as_array()
            .expect("ok")
            .contains(&json!("labels_update"))
    );
    assert_eq!(r[1].as_ref().expect("ok")["arguments"][0]["name"], "input");
    assert_eq!(r[2].as_ref().expect("ok")["title"], "via api");
    assert_eq!(r[3].as_ref().expect("ok")[0]["source"], "Agent");
    assert!(
        r[4].as_ref()
            .expect("ok")
            .to_string()
            .contains("issues_create"),
        "{:?}",
        r[4]
    );
    assert_eq!(r[5], Err("not found: command no_such_op".into()));
    assert!(
        r[6].as_ref().is_err_and(|e| e.starts_with("invalid:")),
        "{:?}",
        r[6]
    );
}

#[test]
fn attach_image_shows_in_the_issue_and_the_comment() {
    let (_d, db) = tmp();
    let (_, out) = raw(
        &db,
        &[
            (
                "create_issue",
                json!({"title":"shot","description":"Look:"}),
            ),
            ("add_comment", json!({"key":"ABC-1","body":"here"})),
            (
                "attach_image",
                json!({"key":"ABC-1","data":PNG,"alt":"the [bug]"}),
            ),
            (
                "attach_image",
                json!({"key":"ABC-1","data":PNG,"mime":"image/png","comment_id":1}),
            ),
            ("get_issue", json!({"key":"ABC-1"})),
            ("attach_image", json!({"key":"ABC-1","data":"aGVsbG8="})),
            (
                "attach_image",
                json!({"key":"ABC-1","data":PNG,"mime":"image/jpeg"}),
            ),
            (
                "attach_image",
                json!({"key":"ABC-1","data":PNG,"comment_id":99}),
            ),
        ],
    );
    let text = |i: usize| -> Value {
        serde_json::from_str(out[i]["content"][0]["text"].as_str().expect("ok"))
            .unwrap_or(Value::Null)
    };
    let id = text(2)["attachment_id"].clone();
    let got = text(4);
    assert_eq!(
        got["issue"]["description"],
        format!("Look:\n\n![the bug](attachment:{id})")
    );
    assert_eq!(
        got["comments"][0]["body"],
        format!("here\n\n![image](attachment:{id})")
    );
    // The same bytes are one attachment, so one image block.
    assert_eq!(out[4]["content"][1]["type"], "image");
    assert_eq!(out[4]["content"][1]["mimeType"], "image/png");
    for i in [5, 6, 7] {
        assert_eq!(out[i]["isError"], json!(true), "{i}: {}", out[i]);
    }
}

#[test]
fn get_project_returns_its_description_images() {
    let (_d, db) = tmp();
    let (_, out) = raw(
        &db,
        &[
            ("create_project", json!({"slug":"cairn","name":"Cairn"})),
            ("create_issue", json!({"title":"holder"})),
            ("attach_image", json!({"key":"ABC-1","data":PNG})),
            (
                "update_project",
                json!({"id":"cairn","description":"Plan ![p](attachment:1)"}),
            ),
            ("get_project", json!({"id":"Cairn"})),
        ],
    );
    let got: Value =
        serde_json::from_str(out[4]["content"][0]["text"].as_str().expect("ok")).expect("ok");
    assert_eq!(got["project"]["name"], "Cairn");
    assert_eq!(got["milestones"], json!([]));
    assert_eq!(out[4]["content"][1]["type"], "image");
}

#[test]
fn guide_and_instructions_carry_the_conventions() {
    let (_d, db) = tmp();
    let (init, out) = raw(&db, &[("guide", json!({}))]);
    let instructions = init["result"]["instructions"].as_str().expect("ok");
    for want in ["similar_issues", "By AI", "guide", "api_call"] {
        assert!(instructions.contains(want), "{want}");
    }
    let guide = out[0]["content"][0]["text"].as_str().expect("ok");
    assert!(
        guide.contains("before_filing") && guide.contains("For AI"),
        "{guide}"
    );
}

#[test]
fn changes_are_credited_to_the_clients_name() {
    let (_d, db) = tmp();
    let got = session(&db, &[("create_issue", json!({"title":"ABC x"}))]);
    let id = got[0].as_ref().expect("created")["id"].to_string();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let log = rt
        .block_on(async {
            let db = taskapp_core::Db::open(&db).await?;
            taskapp_core::history::list_for(&db, "issue", &id).await
        })
        .expect("history");
    assert_eq!(
        log[0].agent.as_deref(),
        Some("t"),
        "the initialize clientInfo name"
    );
}
