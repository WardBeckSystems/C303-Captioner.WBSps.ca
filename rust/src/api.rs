// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API (Application Programming Interface) of the C303s: GET and POST /api/c303, what a worker reads (`ear`) and reports (`heard`), and the devices.
//!
//! Why a separate file: the API reads and changes the state, but touches no audio. Used by: lib.rs, plugin.rs.

use crate::body::{parse, C303Post};
use crate::{save, send, split, types, units, Unit};
use serde_json::{json, Map, Value};
use wbs_rackio::lock;
use wbs_speech::{model::Model, LANGUAGES, SIZES};

/// A worker that did not report for this long is gone, seconds. Why: its last state must not stay on the face.
const GONE_SECONDS: f64 = 5.0;

/// Gives the typed C303 of unit `u`.
fn one(unit: &Unit, now: f64) -> types::C303 {
    let mut live = unit.live.clone();
    if !unit.enable {
        live.state = types::State::Off;
        live.error.clear();
    } else if now - unit.seen > GONE_SECONDS && live.state != types::State::Ready {
        live.state = types::State::Ready;
    }
    types::C303 {
        id: unit.id.clone(),
        enable: unit.enable,
        send: unit.send,
        size: unit.size.clone(),
        lang: unit.lang.clone(),
        talking: unit.enable && unit.talk.as_ref().is_some_and(|talk| !talk.flow.is_empty()),
        air: unit.talk.as_ref().is_some_and(|talk| talk.air),
        live,
        destination: send::group(&unit.id).map(send::destination_text).unwrap_or_default(),
        rows: unit.rows.iter().cloned().collect(),
    }
}

/// Gives the state for GET /api/c303.
pub fn status() -> Value {
    let now = wbs_common::now_seconds();
    let mut guard = lock(units());
    guard.iter_mut().for_each(|unit| unit.purge(now));
    let all = types::C303Reply {
        units: guard.iter().map(|unit| one(unit, now)).collect(),
        models: SIZES.iter().map(|size| { let model = Model::of(size, "en"); types::C303Model { size: (*size).into(), mb: (model.bytes / 1_000_000) as u32, here: model.here() } }).collect(),
        langs: LANGUAGES.iter().map(|language| (*language).into()).collect(),
        refused: wbs_common::profile::refuse_transmit().map(|reason| reason.to_string()).unwrap_or_default(),
    };
    drop(guard);
    serde_json::to_value(all).unwrap_or(Value::Null)
}

/// Gives what the worker of `id` needs to know: its settings and its talker (null: nobody talks, or CAPTION is off).
pub(crate) fn ear(id: &str) -> Value {
    let guard = lock(units());
    let Some(unit) = guard.iter().find(|candidate| candidate.id == id) else { return Value::Null };
    let talk = unit.talk.as_ref().filter(|talk| unit.enable && !talk.flow.is_empty()).map(|talking| json!({"flow": talking.flow, "to": talking.to, "air": talking.air, "since": talking.since}));
    json!({"enable": unit.enable, "send": unit.send, "size": unit.size, "lang": unit.lang, "talk": talk})
}

/// The most characters of a row, of a name in `to` and of an error. A row of the worker has 32.
const LONGEST_TEXT: usize = 128;
/// How far in the future a row can end, seconds. Why: a row that ends later would stay, and keep the older ones too.
const AHEAD_SECONDS: f64 = 10.0;

/// Gives the rows of a report that can be kept: the last `ROWS`, with short texts, none from the future.
fn rows_of(report: &Value, now: f64) -> Vec<types::C303Row> {
    let mut rows = serde_json::from_value::<Vec<types::C303Row>>(report["rows"].clone()).unwrap_or_default();
    rows.retain(|row| row.end <= now + AHEAD_SECONDS && row.at <= now + AHEAD_SECONDS);
    rows.drain(..rows.len().saturating_sub(crate::ROWS));
    for row in &mut rows {
        row.to.truncate(crate::KINDS.len() * crate::EACH as usize);
        std::iter::once(&mut row.text).chain(&mut row.to).for_each(shorten);
    }
    rows
}

/// Cuts a text to `LONGEST_TEXT` characters.
fn shorten(text: &mut String) {
    *text = text.chars().take(LONGEST_TEXT).collect();
}

/// Takes the report of a worker: {id, live, rows}. Why: the faces read every C303 from one place.
pub(crate) fn heard(report: &Value) {
    let mut guard = lock(units());
    let Some(unit) = report["id"].as_str().and_then(|id| guard.iter_mut().find(|candidate| candidate.id == id)) else { return };
    if let Ok(mut live) = serde_json::from_value::<types::Live>(report["live"].clone()) {
        [&mut live.error, &mut live.anc_flow].into_iter().for_each(shorten);
        unit.live = live;
        unit.seen = wbs_common::now_seconds();
    }
    if unit.enable {
        let now = wbs_common::now_seconds();
        unit.rows.extend(rows_of(report, now));
        unit.purge(now);
    }
}

/// Does one POST /api/c303, saves the settings and answers with the state.
pub fn post(object: &Map<String, Value>) -> Result<Value, String> {
    let typed = parse(object)?;
    if typed.send == Some(true) {
        if let Some(why) = wbs_common::profile::refuse_transmit() {
            return Err(why.to_string());
        }
    }
    apply(&mut lock(units()), &typed);
    save();
    send::announce();
    Ok(status())
}

/// Applies a typed body to its C303 ("all": to each one; SEND then only to the turrets).
pub(crate) fn apply(all_units: &mut [Unit], typed: &C303Post) {
    for unit in all_units.iter_mut().filter(|candidate| typed.id == "all" || typed.id == candidate.id) {
        let put = |at: &mut String, to: &Option<String>| if let Some(value) = to { at.clone_from(value) };
        put(&mut unit.size, &typed.size);
        put(&mut unit.lang, &typed.lang);
        if let Some(on) = typed.enable {
            unit.enable = on;
        }
        if let Some(on) = typed.send {
            unit.send = on && matches!(split(&unit.id), Some(("stn", _)));
        }
        if typed.clear == Some(true) {
            unit.rows.clear();
        }
    }
}

/// Gives each C303 as a device. Why: the signal map, BCP-008 and GET /api/plugins.
pub fn devices() -> Vec<wbs_plugin::Device> {
    lock(units()).iter().map(|unit| wbs_plugin::Device {
        id: format!("c303-{}", unit.id),
        label: format!("C303 {}", send::who(&unit.id)),
        kind: "captions".into(),
        on: unit.enable && unit.talk.is_some(),
        writes: Some(unit.live.anc_flow.clone()).filter(|flow| !flow.is_empty()).into_iter().collect(),
        reads: unit.talk.iter().map(|talk| talk.flow.clone()).filter(|flow| !flow.is_empty()).collect(),
        endpoints: vec!["/api/c303".into()],
        // `input_places`: one input place, listed also while nothing is connected (XTM (Ward-Beck XTM console) issue 260)
        extra: json!({"input_places": 1, "model": Model::of(&unit.size, &unit.lang).name(), "send": unit.send}),
    }).collect()
}
