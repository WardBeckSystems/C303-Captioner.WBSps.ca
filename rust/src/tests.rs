// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
use super::*;
use crate::worker::{Said, Voice};
use serde_json::json;

/// Checks that a schema file is `now`, or writes it under `WBS_SCHEMA_BLESS=1`.
fn check_schema(file: &str, now: String, test: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schema").join(file);
    if std::env::var("WBS_SCHEMA_BLESS").is_ok_and(|v| v == "1") {
        std::fs::write(&path, &now).unwrap();
        return;
    }
    assert!(std::fs::read_to_string(&path).unwrap_or_default() == now, "{} is not current: WBS_SCHEMA_BLESS=1 cargo test -p wbs-c303 {test}, then node tools/gen-types.mjs in the XTM", path.display());
}

#[test]
fn schema_is_current() {
    check_schema("c303.schema.json", serde_json::to_string_pretty(&schemars::schema_for!(types::C303s)).unwrap() + "\n", "schema_is_current");
}

#[test]
fn post_schema_is_current() {
    let gen = schemars::gen::SchemaSettings::draft07().with(|s| s.option_add_null_type = false).into_generator();
    check_schema("c303-post.schema.json", serde_json::to_string_pretty(&gen.into_root_schema_for::<body::C303Post>()).unwrap() + "\n", "post_schema_is_current");
}

#[test]
fn typed_body_parses_back_and_a_bad_key_fails_whole() {
    let b = body::C303Post { id: "stn3".into(), enable: Some(true), send: Some(true), size: Some("small".into()), lang: Some("fr".into()), clear: Some(false) };
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(body::parse(v.as_object().unwrap()), Ok(b));
    let p = |v: Value| body::parse(v.as_object().unwrap());
    assert!(p(json!({"enable": true})).is_err(), "whose?");
    assert!(p(json!({"id": "stn9"})).is_err());
    assert!(p(json!({"id": "stn1", "size": "huge"})).is_err());
    assert!(p(json!({"id": "pnl1", "send": true})).is_err(), "a panel is never on the air");
}

#[test]
fn a_change_of_one_leaves_the_others() {
    let mut g: Vec<Unit> = ["stn1", "stn2", "pnl1"].map(|s| Unit::new(s.into())).into();
    let p = |v: Value| body::parse(v.as_object().unwrap()).unwrap();
    api::apply(&mut g, &p(json!({"id": "stn2", "enable": false, "size": "small", "lang": "fr"})));
    assert_eq!(g.iter().map(|u| (u.enable, u.size.as_str(), u.lang.as_str())).collect::<Vec<_>>(), [(false, "base", "en"), (false, "small", "fr"), (false, "base", "en")]);
    api::apply(&mut g, &p(json!({"id": "all", "send": true})));
    assert_eq!(g.iter().map(|u| u.send).collect::<Vec<_>>(), [true, true, false], "SEND is for the turrets");
}

#[test]
fn only_a_talker_that_somebody_hears_is_written_down() {
    let t = |v: Value| watch::talk_of(&v, 5.0);
    assert_eq!(t(json!({"flow": "a", "to": [], "air": false})), None);
    assert_eq!(t(Value::Null), None);
    assert!(t(json!({"flow": "a", "to": [], "air": true})).unwrap().air, "MIC ON to nobody is on the air");
    assert_eq!(t(json!({"flow": "b", "to": ["stn2"]})).unwrap(), Talk { flow: "b".into(), to: vec!["stn2".into()], air: false, since: 5.0 });
}

#[test]
fn a_worker_gets_its_talker_and_its_report_comes_to_its_own_unit() {
    // CAPTION starts off: line 7's user turns theirs on
    let on = body::parse(json!({"id": "line7", "enable": true}).as_object().unwrap()).unwrap();
    api::apply(&mut lock(units()), &on);
    watch::take(&json!({"line7": {"flow": "v", "to": ["pnl1"]}}), 10.0);
    watch::take(&json!({"line7": {"flow": "v", "to": ["pnl2"]}}), 11.0);
    let e = api::ear("line7");
    assert_eq!((&e["talk"]["since"], &e["talk"]["to"]), (&json!(10.0), &json!(["pnl2"])), "the same voice: since it began");
    assert!(api::ear("line6")["talk"].is_null());
    let at = wbs_common::now_f64();
    api::heard(&json!({"id": "line7", "live": types::Live { state: types::State::Listening, ..Default::default() }, "rows": [{"seq": 1, "at": at, "end": at, "text": "STAND BY", "to": ["pnl2"], "air": false}]}));
    let s = status();
    let by = |id: &str| s["units"].as_array().unwrap().iter().find(|u| u["id"] == id).unwrap().clone();
    assert_eq!((&by("line7")["state"], &by("line7")["rows"][0]["text"]), (&json!("listening"), &json!("STAND BY")));
    assert_eq!((&by("line6")["state"], &by("line6")["rows"]), (&json!("off"), &json!([])), "CAPTION off: no Whisper");
    assert_eq!(s["units"].as_array().unwrap().len(), 24);
}

#[test]
fn the_end_of_the_talk_ends_the_phrase() {
    let mut v = Voice::open("no-such-flow", Said::default(), 0.0);
    let rate = wbs_speech::cut::RATE;
    let tone: Vec<f32> = (0..rate).map(|i| 0.3 * (i as f32 * 0.2).sin()).collect();
    assert!(v.cutter.push(&tone, wbs_common::now_f64()).is_empty(), "still talking");
    let p = v.end();
    assert_eq!(p.len(), 1);
    assert!(p[0].pcm.len() >= rate, "the whole word");
    assert!(v.end().is_empty(), "said once");
}

#[test]
fn each_turret_has_a_group_of_its_own_and_a_panel_none() {
    let g: std::collections::BTreeSet<_> = (1..=EACH).filter_map(|n| send::group(&format!("stn{n}"))).collect();
    assert_eq!(g.len(), 8);
    assert!(send::group("pnl1").is_none() && send::group("line8").is_none());
}
