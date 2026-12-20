// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The worker of one C303: it hears its talker, writes the words down with its own Whisper, and sends them.
//!
//! Three threads. Why: the voice must be read on while Whisper thinks, and the captions keep their own pace.
//! - `run`: asks GET /api/c303/ear what its talker does, reads the voice, cuts it into phrases, reports.
//! - `think`: its own model in its own pool of two threads, at a low priority.
//! - send.rs `pace`: the captions on the air, 25 times a second.
//!
//! When the talk ends or goes to other people, the phrase ends too: no word goes to a person who was not talked to.

use crate::{send, types, types::State};
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wbs_rackio::{lock, Reader, MAX_BLOCK, MAX_CHANNELS};
use wbs_speech::cut::{Cutter, Phrase, To16k, RATE};
use wbs_speech::model::Model;
use wbs_speech::rows::timed;
use wbs_speech::whisper::{pool, Ear, CATCH_SECONDS};

/// The time between two looks at its talker while they talk, and while they rest; and between two reads of the voice.
const LOOK: Duration = Duration::from_millis(150);
const REST: Duration = Duration::from_millis(500);
const READ: Duration = Duration::from_millis(30);
/// The voice is read from the start of the talk, at most this far back, seconds.
const BACK_S: f64 = 2.0;
/// The talk began up to this long before the look that found it, seconds. Why: the first word is said within that look.
const PRE_S: f64 = 0.25;
/// How long the model stays loaded after the last word. Why: it takes 300 MB or more, and up to 24 can have one.
const KEEP: Duration = Duration::from_secs(120);
/// The threads of one recognizer. Why: eight announcers who talk at once must leave the cores to the audio.
const THREADS: usize = 2;

/// To whom a phrase was said.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Said {
    pub to: Vec<String>,
    pub air: bool,
}

/// What the three threads of one C303 share.
#[derive(Default)]
pub(crate) struct Shared {
    pub enable: bool,
    pub send: bool,
    pub size: String,
    pub lang: String,
    pub live: types::Live,
    /// The rows that are not reported yet.
    pub rows: Vec<types::C303Row>,
    pub seq: u32,
    pub last: Option<Instant>,
}

/// One talker's voice, cut into phrases.
pub(crate) struct Voice {
    flow: String,
    pub(crate) said: Said,
    voice: Option<(Reader, usize)>,
    to16: To16k,
    pub(crate) cutter: Cutter,
}

impl Voice {
    /// Opens the voice `flow` at the time `since` (unix seconds).
    pub(crate) fn open(flow: &str, said: Said, since: f64) -> Voice {
        let voice = Reader::open(flow).filter(|r| (1..=MAX_CHANNELS).contains(&r.channels())).map(|r| {
            let len = r.len().max(1);
            let back = ((r.rate() as f64 * (wbs_common::now_f64() - since + PRE_S).clamp(0.0, BACK_S)) as usize).min(len / 2);
            let at = (r.head().unwrap_or(0) + len - back) % len;
            (r, at)
        });
        let rate = voice.as_ref().map_or(48_000, |v| v.0.rate());
        Voice { flow: flow.into(), said, voice, to16: To16k::new(rate), cutter: Cutter::default() }
    }
    /// Reads what is new. Gives the phrases that ended.
    fn read(&mut self) -> Vec<Phrase> {
        let mut out = Vec::new();
        let Some((r, cursor)) = self.voice.as_mut() else { return out };
        let len = r.len().max(1);
        let Some(head) = r.head() else { return out };
        let mut left = (head + len - *cursor) % len;
        if left > len / 5 * 4 {
            (*cursor, left) = ((head + len - MAX_BLOCK) % len, MAX_BLOCK);
        }
        while left > 0 {
            let n = left.min(MAX_BLOCK);
            let block = r.read(*cursor, n);
            *cursor = (*cursor + n) % len;
            left -= n;
            let k = 1.0 / block.len().max(1) as f32;
            let mono: Vec<f32> = (0..block.first().map_or(0, Vec::len)).map(|i| block.iter().map(|c| c[i]).sum::<f32>() * k).collect();
            let at = wbs_common::now_f64() - left as f64 / r.rate().max(1) as f64;
            out.extend(self.cutter.push(&self.to16.push(&mono), at));
        }
        out
    }
    /// Ends the phrase that is being said: the talk is over, or goes to other people.
    pub(crate) fn end(&mut self) -> Vec<Phrase> {
        let mut out = self.read();
        out.extend(self.cutter.push(&vec![0.0; RATE * 6 / 10], wbs_common::now_f64() + 0.6));
        self.cutter = Cutter::default();
        out
    }
}

/// Runs the C303 `kind` `n` until the Tap stops. Why: a worker process, or a thread of a Tap in one process.
pub(crate) fn run(kind: &'static str, n: u32) {
    let id = format!("{kind}{n}");
    // The row numbers start from the clock. Why: a receiver drops a number that it has seen.
    let sh = Arc::new(Mutex::new(Shared { seq: wbs_common::now_f64() as u32, ..Shared::default() }));
    let (tx, rx) = std::sync::mpsc::sync_channel(16);
    {
        let (a, b) = ((id.clone(), sh.clone()), (id.clone(), sh.clone()));
        wbs_plugin::spawn_named(&format!("{id}-whisper"), move || think(&a.0, &a.1, &rx));
        wbs_plugin::spawn_named(&format!("{id}-anc"), move || send::pace(&b.0, &b.1));
    }
    let mut voice: Option<Voice> = None;
    let mut looked: Option<Instant> = None;
    let mut told = (Value::Null, Instant::now());
    while !wbs_common::is_shutting_down() {
        if !wbs_common::demand::awake() {
            voice = None;
            std::thread::sleep(REST);
            continue;
        }
        if looked.is_none_or(|t| t.elapsed() >= LOOK) {
            looked = Some(Instant::now());
            // No answer (its plugin starts again): it rests.
            let v = wbs_plugin::route_get("/api/c303/ear", &format!("id={id}")).and_then(|r| wbs_plugin::params::reply_value(&r)).unwrap_or(Value::Null);
            let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            {
                let mut g = lock(&sh);
                (g.enable, g.send) = (v["enable"] == true, v["send"] == true);
                if v.is_object() {
                    (g.size, g.lang) = (s("size"), s("lang"));
                }
            }
            let t = &v["talk"];
            let now = t["flow"].as_str().map(|f| (f.to_string(), Said {
                to: t["to"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect(),
                air: t["air"] == true,
            }));
            let same = matches!((&voice, &now), (Some(a), Some((flow, said))) if a.flow == *flow && a.said == *said);
            if !same {
                // Other people, or another voice, from now on. The same voice goes on where it is.
                let goes_on = matches!((&voice, &now), (Some(a), Some((flow, _))) if a.flow == *flow);
                if let Some(old) = voice.as_mut() {
                    let p = old.end();
                    hand(&tx, &sh, &old.said, p);
                }
                match (now, &mut voice) {
                    (Some((_, said)), Some(a)) if goes_on => a.said = said,
                    (Some((flow, said)), v) => *v = Some(Voice::open(&flow, said, t["since"].as_f64().unwrap_or(f64::MAX))),
                    (None, v) => *v = None,
                }
            } else if let Some(a) = voice.as_mut().filter(|a| a.voice.is_none()) {
                *a = Voice::open(&a.flow.clone(), a.said.clone(), wbs_common::now_f64()); // Its flow was not there yet.
            }
            report(&id, &sh, &mut told);
        }
        if let Some(a) = voice.as_mut() {
            lock(&sh).last = Some(Instant::now());
            let p = a.read();
            hand(&tx, &sh, &a.said, p);
        }
        std::thread::sleep(if voice.is_some() { READ } else { REST });
    }
}

/// Gives the phrases to the recognizer. One that finds no place is lost, and counted: the newest words count.
fn hand(tx: &SyncSender<(Said, Phrase)>, sh: &Mutex<Shared>, said: &Said, phrases: Vec<Phrase>) {
    for p in phrases {
        if let Err(TrySendError::Full(_)) = tx.try_send((said.clone(), p)) {
            lock(sh).live.dropped += 1;
        }
    }
}

/// Reports the state and the new rows when one changed, and each 2 s. Why: the face shows them.
fn report(id: &str, sh: &Mutex<Shared>, told: &mut (Value, Instant)) {
    let (live, rows) = { let mut g = lock(sh); (json!(g.live), std::mem::take(&mut g.rows)) };
    if rows.is_empty() && live == told.0 && told.1.elapsed() < Duration::from_secs(2) {
        return;
    }
    let body = json!({"id": id, "live": live, "rows": rows}).to_string();
    if !matches!(wbs_plugin::route_post("/api/c303/heard", &body), Some(Ok(_))) {
        // Its plugin is away (a roll): the rows go with the next report.
        let mut g = lock(sh);
        let newer = std::mem::replace(&mut g.rows, rows);
        g.rows.extend(newer);
        return;
    }
    *told = (live, Instant::now());
}

/// The recognizer: loads the model at the first phrase, writes each phrase down, and lets the model go after KEEP.
fn think(id: &str, sh: &Mutex<Shared>, rx: &Receiver<(Said, Phrase)>) {
    let pool = pool(THREADS);
    let mut ear: Option<(String, Ear)> = None;
    let mut retry: Option<Instant> = None;
    let mut held: Option<(Said, Phrase)> = None;
    let set = |s: State| lock(sh).live.state = s;
    while !wbs_common::is_shutting_down() {
        let (enable, size, lang, busy) = { let g = lock(sh); (g.enable, g.size.clone(), g.lang.clone(), g.last.is_some_and(|t| t.elapsed() < KEEP)) };
        if !enable || !busy {
            (ear, held, retry) = (None, None, None);
            while rx.try_recv().is_ok() {}
            let mut g = lock(sh);
            (g.live.state, g.live.error) = (if enable { State::Ready } else { State::Off }, String::new());
            drop(g);
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let model = Model::of(&size, &lang);
        let key = format!("{}|{lang}", model.name());
        if ear.as_ref().is_none_or(|(k, _)| *k != key) {
            ear = None;
            if retry.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let go = || { let g = lock(sh); g.enable && g.size == size && g.lang == lang };
            let got = (|| {
                if !model.here() {
                    set(State::Download);
                    model.fetch(&go, &|p| lock(sh).live.progress = p)?;
                }
                set(State::Loading);
                Ear::load(&model.dir(), &lang)
            })();
            match got {
                Ok(e) => {
                    wbs_log::info("c303", &format!("{id}: its own whisper-{} is loaded", model.name()));
                    lock(sh).live.error.clear();
                    (ear, retry) = (Some((key, e)), None);
                }
                Err(_) if !go() => {}
                Err(e) => {
                    wbs_log::warn("c303", &format!("{id}: {e}"));
                    let mut g = lock(sh);
                    (g.live.state, g.live.error) = (State::Error, e);
                    retry = Some(Instant::now());
                }
            }
            continue;
        }
        set(State::Listening);
        let (said, mut p) = match held.take().map(Ok).unwrap_or_else(|| rx.recv_timeout(Duration::from_millis(200))) {
            Ok(x) => x,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => return,
        };
        // What waits already goes with it, when it was said to the same people. Why: it catches up.
        while p.pcm.len() < RATE * CATCH_SECONDS {
            match rx.try_recv() {
                Ok((s, n)) if s == said => p.join(n),
                Ok(x) => {
                    held = Some(x);
                    break;
                }
                Err(_) => break,
            }
        }
        set(State::Writing);
        let Some((_, e)) = ear.as_mut() else { continue };
        let text = match &pool {
            Some(x) => x.install(|| e.hear(&p.pcm)),
            None => e.hear(&p.pcm),
        };
        match text {
            Ok(t) if !t.is_empty() && lock(sh).enable => wrote(id, sh, &said, &p, &t),
            Ok(_) => {}
            Err(e) => lock(sh).live.error = e,
        }
    }
}

/// Takes a written phrase: into the rows, to the people talked to, and on the air.
fn wrote(id: &str, sh: &Mutex<Shared>, said: &Said, p: &Phrase, text: &str) {
    let rows: Vec<types::C303Row> = {
        let mut g = lock(sh);
        g.live.lag_s = ((wbs_common::now_f64() - p.end) * 10.0).round() / 10.0;
        g.live.error.clear();
        let rows: Vec<_> = timed(p.at, p.end, text).into_iter().map(|(at, end, text)| {
            g.seq = g.seq.wrapping_add(1);
            types::C303Row { seq: g.seq, at, end, text, to: said.to.clone(), air: said.air }
        }).collect();
        g.rows.extend(rows.clone());
        rows
    };
    if said.air {
        send::say(id, &rows);
    }
    if !said.to.is_empty() {
        // The chat room writes it as ANC, marked SPOKEN and TO: only the people talked to show it.
        let body = json!({"say": {"id": id, "to": said.to, "text": text}});
        if let Some(Err(e)) = wbs_plugin::route_post("/api/anc", &body.to_string()) {
            lock(sh).live.error = format!("to the panels: {e}");
        }
    }
}
