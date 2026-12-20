// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The C303 Captioning Module (INTERCOM): each announcer goes through a closed captioner of their own.
//!
//! The user asked for it (user, 2026-12-16: "I would like each announcer to go through a closed caption module. So we
//! need a C303, the Captioning 303 module", "this is what the intercom should use to accomplish all the encoding of
//! the panel traffic", "each whisper module should be independent", "the C304 is a remote for this and should be on the
//! terminal").
//!
//! There are 24: one for each M7886 turret (stn1 … 8), each M7880 panel (pnl1 … 8) and each line (line1 … 8).
//!
//! ```text
//!   GET /api/coms/talk ─► watch.rs: who talks, with which voice, to whom, on the air or not
//!                              │ wakes the worker of that C303
//!   worker.rs (one process for each C303): its voice ─► phrases ─► its own Whisper ─► text
//!        ├► to the people that it talks to: POST /api/anc {say} (marked SPOKEN and TO; the ANC (ancillary data) screens show it)
//!        ├► `MIC ON` (a turret): on the air: rows as timed records (50 / 02) and CEA-608 (61 / 01), to an MXL (Media eXchange Layer) data flow,
//!        │    and while SEND is on to 239.40.<octet 4>.<10 + n>:5040 (ST 2110-40)
//!        └► its rows and its state: POST /api/c303/heard
//! ```
//!
//! Independent: each C303 has its own process (ward-beck-cc-turret-3 …), its own recognizer, model, language, switch
//! and fault. One that stops, or that is busy, does not hold another. A process starts when its talker first talks, and
//! lets the model go after two minutes of rest.
//!
//! The voice itself is not delayed: the C303 listens to it at the end of the turret's chain, after the M466.
//! The words are kept in memory only, five minutes: none goes to the disk or the log. TALKBACK words go to the people
//! talked to and never to the captions on the air.
//!
//! ```text
//! GET  /api/c303                 every C303: its settings, its state, its last rows
//! GET  /api/c303/ear?id=stn3     what one worker needs to know
//! POST /api/c303                 {id: "stn3" | "all", enable?, send?, size?, lang?, clear?}
//! POST /api/c303/heard           the report of a worker
//! ```

mod api;
/// The POST body and its check.
pub mod body;
mod plugin;
mod send;
#[cfg(test)]
mod tests;
/// The GET reply.
pub mod types;
mod watch;
mod worker;
pub use api::{devices, post, status};
pub use plugin::plug;

use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use wbs_rackio::lock;

/// The three kinds of talker, and how many of each. Why: the plan of a split Tap names the workers by these kinds
/// (host/racks.toml).
pub const KINDS: [&str; 3] = ["stn", "pnl", "line"];
/// How many talkers of each kind.
pub const EACH: u32 = 8;
/// The seconds that a row is kept, and the most rows. Why: no analyzer keeps more than five minutes (user, 2026-12-05),
/// and a face shows no more rows.
pub const KEEP_SECONDS: f64 = 300.0;
/// The most rows that a C303 keeps.
pub const ROWS: usize = 12;

/// Gives the kind and number of an id: "stn3" → ("stn", 3). None: no C303 has it.
pub fn split(id: &str) -> Option<(&'static str, u32)> {
    KINDS.iter().find_map(|kind| id.strip_prefix(kind).and_then(|number| number.parse().ok()).filter(|number| (1..=EACH).contains(number)).map(|number| (*kind, number)))
}

/// What a talker does now (GET /api/coms/talk), and since when. Why: no word from before the talk is written down.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Talk {
    pub flow: String,
    pub to: Vec<String>,
    pub air: bool,
    pub since: f64,
}

/// One C303.
pub(crate) struct Unit {
    pub id: String,
    pub enable: bool,
    pub send: bool,
    pub size: String,
    pub lang: String,
    // live
    pub talk: Option<Talk>,
    pub live: types::Live,
    pub rows: VecDeque<types::C303Row>,
    /// When its worker last reported, unix seconds (0: never).
    pub seen: f64,
}

impl Unit {
    /// CAPTION starts off: each user turns their own Whisper on and off as they need it, on the C303 or on the C304 of
    /// their terminal (user, 2026-12-17: "whispers should be turned on and off as needed, the user has to turn their
    /// whisper on and off"). Why: 24 Whispers listening at once were the Tap's biggest load (CM444 SPREAD).
    fn new(id: String) -> Unit {
        Unit { id, enable: false, send: false, size: "base".into(), lang: "en".into(), talk: None, live: types::Live::default(), rows: VecDeque::new(), seen: 0.0 }
    }
    /// Drops the rows older than five minutes. Why: the rule holds also while nothing is said.
    fn purge(&mut self, now: f64) {
        while self.rows.len() > ROWS || self.rows.front().is_some_and(|row| now - row.end > KEEP_SECONDS) {
            self.rows.pop_front();
        }
    }
}

/// Gives every C303: the turrets, the panels, the lines.
pub(crate) fn units() -> &'static Mutex<Vec<Unit>> {
    static UNITS: OnceLock<Mutex<Vec<Unit>>> = OnceLock::new();
    UNITS.get_or_init(|| Mutex::new(KINDS.iter().flat_map(|kind| (1..=EACH).map(move |number| Unit::new(format!("{kind}{number}")))).collect()))
}

/// Gives the path of c303.json, beside the Tap's log.
fn file() -> std::path::PathBuf {
    wbs_log::log_path().with_file_name("c303.json")
}

/// Saves the settings (never the words). Why: they stay after a restart of the Tap.
pub(crate) fn save() {
    let settings: Map<String, Value> = lock(units()).iter().map(|unit| (unit.id.clone(), json!({"enable": unit.enable, "asked": true, "send": unit.send, "size": unit.size, "lang": unit.lang}))).collect();
    if let Err(error) = std::fs::write(file(), Value::Object(settings).to_string()) {
        wbs_log::warn("c303", &format!("could not save {}: {error}", file().display()));
    }
}

/// Brings back the settings, then watches the talkers. Why: the plugin calls it once.
pub(crate) fn start() {
    if let Some(Value::Object(all)) = std::fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str(&text).ok()) {
        for (id, value) in all {
            let Value::Object(mut object) = value else { continue };
            object.insert("id".into(), id.into());
            // a CAPTION saved before it started off was the old default, not the user's: only one asked for stays on
            if object.remove("asked") != Some(Value::Bool(true)) {
                object.remove("enable");
            }
            if let Ok(typed) = body::parse(&object) {
                api::apply(&mut lock(units()), &typed);
            }
        }
    }
    watch::start();
}
