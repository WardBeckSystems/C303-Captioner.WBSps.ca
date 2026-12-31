// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
use super::*;
use crate::worker::{Said, Voice};
use serde_json::json;

/// Checks that a schema file is `now`, or writes it under `WBS_SCHEMA_BLESS=1`.
fn check_schema(file: &str, now: String, test: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schema").join(file);
    if std::env::var("WBS_SCHEMA_BLESS").is_ok_and(|value| value == "1") {
        std::fs::write(&path, &now).unwrap();
        return;
    }
    assert!(std::fs::read_to_string(&path).unwrap_or_default() == now, "{} is not current: WBS_SCHEMA_BLESS=1 cargo test -p wbs-c303 {test}, then node tools/gen-types.mjs in the XTM", path.display());
}

#[test]
fn schema_is_current() {
    check_schema("c303.schema.json", serde_json::to_string_pretty(&schemars::schema_for!(types::C303Reply)).unwrap() + "\n", "schema_is_current");
}

#[test]
fn post_schema_is_current() {
    let generator = schemars::gen::SchemaSettings::draft07().with(|settings| settings.option_add_null_type = false).into_generator();
    check_schema("c303-post.schema.json", serde_json::to_string_pretty(&generator.into_root_schema_for::<body::C303Post>()).unwrap() + "\n", "post_schema_is_current");
}

#[test]
fn typed_body_parses_back_and_a_bad_key_fails_whole() {
    let typed = body::C303Post { id: "stn3".into(), enable: Some(true), send: Some(true), size: Some("small".into()), lang: Some("fr".into()), clear: Some(false) };
    let value = serde_json::to_value(&typed).unwrap();
    assert_eq!(body::parse(value.as_object().unwrap()), Ok(typed));
    let parse = |value: Value| body::parse(value.as_object().unwrap());
    assert!(parse(json!({"enable": true})).is_err(), "whose?");
    assert!(parse(json!({"id": "stn9"})).is_err());
    assert!(parse(json!({"id": "stn1", "size": "huge"})).is_err());
    assert!(parse(json!({"id": "pnl1", "send": true})).is_err(), "a panel is never on the air");
}

#[test]
fn a_change_of_one_leaves_the_others() {
    let mut all_units: Vec<Unit> = ["stn1", "stn2", "pnl1"].map(|id| Unit::new(id.into())).into();
    let parse = |value: Value| body::parse(value.as_object().unwrap()).unwrap();
    api::apply(&mut all_units, &parse(json!({"id": "stn2", "enable": false, "size": "small", "lang": "fr"})));
    assert_eq!(all_units.iter().map(|unit| (unit.enable, unit.size.as_str(), unit.lang.as_str())).collect::<Vec<_>>(), [(false, "base", "en"), (false, "small", "fr"), (false, "base", "en")]);
    api::apply(&mut all_units, &parse(json!({"id": "all", "send": true})));
    assert_eq!(all_units.iter().map(|unit| unit.send).collect::<Vec<_>>(), [true, true, false], "SEND is for the turrets");
}

#[test]
fn only_a_talker_that_somebody_hears_is_written_down() {
    let talk_of = |value: Value| watch::talk_of(&value, 5.0);
    assert_eq!(talk_of(json!({"flow": "a", "to": [], "air": false})), None);
    assert_eq!(talk_of(Value::Null), None);
    assert!(talk_of(json!({"flow": "a", "to": [], "air": true})).unwrap().air, "MIC ON to nobody is on the air");
    assert_eq!(talk_of(json!({"flow": "b", "to": ["stn2"]})).unwrap(), Talk { flow: "b".into(), to: vec!["stn2".into()], air: false, since: 5.0 });
}

#[test]
fn a_worker_gets_its_talker_and_its_report_comes_to_its_own_unit() {
    // CAPTION starts off: line 7's user turns theirs on
    let on = body::parse(json!({"id": "line7", "enable": true}).as_object().unwrap()).unwrap();
    api::apply(&mut lock(units()), &on);
    watch::take(&json!({"line7": {"flow": "v", "to": ["pnl1"]}}), 10.0);
    watch::take(&json!({"line7": {"flow": "v", "to": ["pnl2"]}}), 11.0);
    let ear = api::ear("line7");
    assert_eq!((&ear["talk"]["since"], &ear["talk"]["to"]), (&json!(10.0), &json!(["pnl2"])), "the same voice: since it began");
    assert!(api::ear("line6")["talk"].is_null());
    let at = wbs_common::now_seconds();
    api::heard(&json!({"id": "line7", "live": types::Live { state: types::State::Listening, ..Default::default() }, "rows": [{"seq": 1, "at": at, "end": at, "text": "STAND BY", "to": ["pnl2"], "air": false}]}));
    let state = status();
    let by = |id: &str| state["units"].as_array().unwrap().iter().find(|unit| unit["id"] == id).unwrap().clone();
    assert_eq!((&by("line7")["state"], &by("line7")["rows"][0]["text"]), (&json!("listening"), &json!("STAND BY")));
    assert_eq!((&by("line6")["state"], &by("line6")["rows"]), (&json!("off"), &json!([])), "CAPTION off: no Whisper");
    assert_eq!(state["units"].as_array().unwrap().len(), 24);
}

#[test]
fn the_end_of_the_talk_ends_the_phrase() {
    let mut voice = Voice::open("no-such-flow", Said::default(), 0.0);
    let rate = wbs_speech::cut::RATE;
    let tone: Vec<f32> = (0..rate).map(|index| 0.3 * (index as f32 * 0.2).sin()).collect();
    assert!(voice.cutter.push(&tone, wbs_common::now_seconds()).is_empty(), "still talking");
    let phrases = voice.end();
    assert_eq!(phrases.len(), 1);
    assert!(phrases[0].pcm.len() >= rate, "the whole word");
    assert!(voice.end().is_empty(), "said once");
}

#[test]
fn each_turret_has_a_group_of_its_own_and_a_panel_none() {
    let groups: std::collections::BTreeSet<_> = (1..=EACH).filter_map(|number| send::group(&format!("stn{number}"))).collect();
    assert_eq!(groups.len(), 8);
    assert!(send::group("pnl1").is_none() && send::group("line8").is_none());
}

#[test]
fn a_report_cannot_fill_the_memory_or_keep_old_rows() {
    let on = body::parse(json!({"id": "line8", "enable": true}).as_object().unwrap()).unwrap();
    api::apply(&mut lock(units()), &on);
    let now = wbs_common::now_seconds();
    let row = |sequence: usize, end: f64| json!({"seq": sequence, "at": now, "end": end, "text": "é".repeat(5000), "to": vec!["x".repeat(5000); 500], "air": false});
    let mut rows: Vec<serde_json::Value> = (1..=100).map(|sequence| row(sequence, now)).collect();
    rows.push(row(101, now + 1e9));
    api::heard(&json!({"id": "line8", "live": types::Live { error: "e".repeat(5000), ..Default::default() }, "rows": rows}));
    let guard = lock(units());
    let unit = guard.iter().find(|unit| unit.id == "line8").unwrap();
    assert_eq!((unit.rows.len(), unit.rows[0].sequence), (ROWS, 89), "the last rows, and none from the future");
    assert!(unit.rows.iter().all(|row| row.text.chars().count() == 128 && row.to.len() == 24 && row.to[0].len() == 128));
    assert_eq!(unit.live.error.len(), 128);
}

#[test]
fn a_name_is_one_short_line() {
    assert_eq!(send::name("stn1", &json!({"STN1": " Kim\r\nLee "})), "Kim  Lee");
    assert_eq!(send::name("stn1", &json!({"STN1": "\n"})), "ANNOUNCER 1");
    assert_eq!(send::name("stn1", &json!({"STN1": "x".repeat(1000)})).len(), 64);
}

#[test]
fn rows_that_wait_have_a_limit_and_the_oldest_go_first() {
    let mut shared = worker::Shared::default();
    let row = |sequence: u32| types::C303Row { sequence, at: 0.0, end: 0.0, text: String::new(), to: Vec::new(), air: false };
    shared.add_rows((1..=150).map(row));
    assert_eq!((shared.rows.len(), shared.live.rows_lost), (150, 0));
    shared.add_rows((151..=260).map(row));
    assert_eq!((shared.rows.len(), shared.rows[0].sequence, shared.live.rows_lost), (200, 61, 60));
}
