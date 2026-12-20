// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of the C303s: GET and POST /api/c303, what a worker reads (`ear`) and reports (`heard`), and the devices.
//!
//! Why a separate file: the API reads and changes the state, but touches no audio. Used by: lib.rs, plugin.rs.

use crate::body::{parse, C303Post};
use crate::{save, send, split, types, units, Unit};
use serde_json::{json, Map, Value};
use wbs_rackio::lock;
use wbs_speech::{model::Model, LANGUAGES, SIZES};

/// A worker that did not report for this long is gone, seconds. Why: its last state must not stay on the face.
const GONE_S: f64 = 5.0;

/// Gives the typed C303 of unit `u`.
fn one(u: &Unit, now: f64) -> types::C303 {
    let mut live = u.live.clone();
    if !u.enable {
        live.state = types::State::Off;
        live.error.clear();
    } else if now - u.seen > GONE_S && live.state != types::State::Ready {
        live.state = types::State::Ready;
    }
    types::C303 {
        id: u.id.clone(),
        enable: u.enable,
        send: u.send,
        size: u.size.clone(),
        lang: u.lang.clone(),
        talking: u.enable && u.talk.as_ref().is_some_and(|t| !t.flow.is_empty()),
        air: u.talk.as_ref().is_some_and(|t| t.air),
        live,
        dest: send::group(&u.id).map(send::dest_text).unwrap_or_default(),
        rows: u.rows.iter().cloned().collect(),
    }
}

/// Gives the state for GET /api/c303.
pub fn status() -> Value {
    let now = wbs_common::now_f64();
    let mut g = lock(units());
    g.iter_mut().for_each(|u| u.purge(now));
    let all = types::C303s {
        units: g.iter().map(|u| one(u, now)).collect(),
        models: SIZES.iter().map(|s| { let m = Model::of(s, "en"); types::C303Model { size: (*s).into(), mb: (m.bytes / 1_000_000) as u32, here: m.here() } }).collect(),
        langs: LANGUAGES.iter().map(|s| (*s).into()).collect(),
        refused: wbs_common::profile::refuse_transmit().map(|s| s.to_string()).unwrap_or_default(),
    };
    drop(g);
    serde_json::to_value(all).unwrap_or(Value::Null)
}

/// Gives what the worker of `id` needs to know: its settings and its talker (null: nobody talks, or CAPTION is off).
pub(crate) fn ear(id: &str) -> Value {
    let g = lock(units());
    let Some(u) = g.iter().find(|u| u.id == id) else { return Value::Null };
    let talk = u.talk.as_ref().filter(|t| u.enable && !t.flow.is_empty()).map(|t| json!({"flow": t.flow, "to": t.to, "air": t.air, "since": t.since}));
    json!({"enable": u.enable, "send": u.send, "size": u.size, "lang": u.lang, "talk": talk})
}

/// Takes the report of a worker: {id, live, rows}. Why: the faces read every C303 from one place.
pub(crate) fn heard(v: &Value) {
    let mut g = lock(units());
    let Some(u) = v["id"].as_str().and_then(|id| g.iter_mut().find(|u| u.id == id)) else { return };
    if let Ok(live) = serde_json::from_value(v["live"].clone()) {
        u.live = live;
        u.seen = wbs_common::now_f64();
    }
    if u.enable {
        u.rows.extend(serde_json::from_value::<Vec<types::C303Row>>(v["rows"].clone()).unwrap_or_default());
        u.purge(wbs_common::now_f64());
    }
}

/// Does one POST /api/c303, saves the settings and answers with the state.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    let b = parse(d)?;
    if b.send == Some(true) {
        if let Some(why) = wbs_common::profile::refuse_transmit() {
            return Err(why.to_string());
        }
    }
    apply(&mut lock(units()), &b);
    save();
    send::announce();
    Ok(status())
}

/// Applies a typed body to its C303 ("all": to each one; SEND then only to the turrets).
pub(crate) fn apply(g: &mut [Unit], b: &C303Post) {
    for u in g.iter_mut().filter(|u| b.id == "all" || b.id == u.id) {
        let put = |at: &mut String, to: &Option<String>| if let Some(v) = to { at.clone_from(v) };
        put(&mut u.size, &b.size);
        put(&mut u.lang, &b.lang);
        if let Some(on) = b.enable {
            u.enable = on;
        }
        if let Some(on) = b.send {
            u.send = on && matches!(split(&u.id), Some(("stn", _)));
        }
        if b.clear == Some(true) {
            u.rows.clear();
        }
    }
}

/// Gives each C303 as a device. Why: the signal map, BCP-008 and GET /api/plugins.
pub fn devices() -> Vec<wbs_plugin::Device> {
    lock(units()).iter().map(|u| wbs_plugin::Device {
        id: format!("c303-{}", u.id),
        label: format!("C303 {}", send::who(&u.id)),
        kind: "captions".into(),
        on: u.enable && u.talk.is_some(),
        writes: Some(u.live.anc_flow.clone()).filter(|f| !f.is_empty()).into_iter().collect(),
        reads: u.talk.iter().map(|t| t.flow.clone()).filter(|f| !f.is_empty()).collect(),
        endpoints: vec!["/api/c303".into()],
        extra: json!({"model": Model::of(&u.size, &u.lang).name(), "send": u.send}),
    }).collect()
}
