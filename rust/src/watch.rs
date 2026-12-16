// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Watches who talks (GET /api/coms/talk), writes it into each C303, and wakes the worker of a C303 at its first talk.
//!
//! Why a separate file: one look serves all 24, so that 24 workers do not ask the intercom.

use crate::{split, units, worker, Talk, EACH, KINDS};
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::Duration;
use wbs_rackio::lock;

/// The time between two looks.
const LOOK: Duration = Duration::from_millis(150);

/// Reads one talker of GET /api/coms/talk. None: nobody hears it (no destination and not on the air).
pub(crate) fn talk_of(v: &Value, now: f64) -> Option<Talk> {
    let to: Vec<String> = v["to"].as_array()?.iter().filter_map(|d| d.as_str().map(String::from)).collect();
    let air = v["air"] == true;
    (air || !to.is_empty()).then(|| Talk { flow: v["flow"].as_str().unwrap_or_default().into(), to, air, since: now })
}

/// Puts the talkers into the C303s. Gives the ids that are on and talk now with a voice.
pub(crate) fn take(all: &Value, now: f64) -> Vec<String> {
    let mut out = Vec::new();
    for u in lock(units()).iter_mut() {
        let mut t = talk_of(&all[&u.id], now);
        if let (Some(t), Some(old)) = (&mut t, &u.talk) {
            if t.flow == old.flow {
                t.since = old.since;
            }
        }
        u.talk = t;
        if u.enable && u.talk.as_ref().is_some_and(|t| !t.flow.is_empty()) {
            out.push(u.id.clone());
        }
    }
    out
}

/// Starts the workers that run in this process, and the watch. Why: in a split Tap each C303 is its own process, started
/// at its first talk (host/racks.toml `lazy`); in one process it is a thread.
pub(crate) fn start() {
    let krate = env!("CARGO_PKG_NAME");
    for (kind, n) in KINDS.iter().flat_map(|k| (1..=EACH).map(move |n| (*k, n))) {
        if !wbs_plugin::process::worker_elsewhere(krate, kind, n) {
            wbs_plugin::spawn_named(&format!("c303-{kind}{n}"), move || worker::run(kind, n));
        }
    }
    wbs_plugin::spawn_named("c303-watch", move || {
        let mut up: BTreeSet<String> = BTreeSet::new();
        let mut told = 0u32;
        while !wbs_common::is_shutting_down() {
            std::thread::sleep(LOOK);
            told += 1;
            if told % 200 == 20 {
                crate::send::announce(); // Discovery waits some time before it announces anything.
            }
            // A Tap that sleeps moves no audio: nobody can be heard.
            let all = if wbs_common::demand::awake() { wbs_plugin::route_get("/api/coms/talk", "").and_then(|r| wbs_plugin::params::reply_value(&r)).unwrap_or(Value::Null) } else { Value::Null };
            for id in take(&all, wbs_common::now_f64()) {
                let Some((kind, n)) = split(&id) else { continue };
                if !up.contains(&id) && wbs_plugin::process::worker_elsewhere(krate, kind, n) && wbs_plugin::process::wake_worker(krate, kind, n) {
                    wbs_log::info("c303", &format!("{id} talks: its captioner runs"));
                    up.insert(id);
                }
            }
        }
    });
}
