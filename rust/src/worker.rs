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
use wbs_rackio::{lock, Reader, MAXIMUM_BLOCK, MAXIMUM_CHANNELS};
use wbs_speech::cut::{Cutter, Phrase, To16Kilohertz, RATE};
use wbs_speech::model::Model;
use wbs_speech::rows::timed;
use wbs_speech::whisper::{pool, Ear, CATCH_SECONDS};

/// The time between two looks at its talker while they talk, and while they rest; and between two reads of the voice.
const LOOK: Duration = Duration::from_millis(150);
const REST: Duration = Duration::from_millis(500);
const READ: Duration = Duration::from_millis(30);
/// The voice is read from the start of the talk, at most this far back, seconds.
const BACK_SECONDS: f64 = 2.0;
/// The talk began up to this long before the look that found it, seconds. Why: the first word is said within that look.
const BEFORE_SECONDS: f64 = 0.25;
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
    pub sequence: u32,
    pub last: Option<Instant>,
}

/// The most rows that wait for the page service. Why: it can be away, and it keeps only the last few in any case.
const MOST_ROWS: usize = 200;

impl Shared {
    /// Puts rows behind those that wait. When there are too many, the oldest go and are counted.
    pub(crate) fn add_rows(&mut self, rows: impl IntoIterator<Item = types::C303Row>) {
        self.rows.extend(rows);
        let excess = self.rows.len().saturating_sub(MOST_ROWS);
        self.rows.drain(..excess);
        self.live.rows_lost += excess as u64;
    }
}

/// One talker's voice, cut into phrases.
pub(crate) struct Voice {
    flow: String,
    pub(crate) said: Said,
    voice: Option<(Reader, usize)>,
    to_16_kilohertz: To16Kilohertz,
    pub(crate) cutter: Cutter,
}

impl Voice {
    /// Opens the voice `flow` at the time `since` (unix seconds).
    pub(crate) fn open(flow: &str, said: Said, since: f64) -> Voice {
        let voice = Reader::open(flow).filter(|reader| (1..=MAXIMUM_CHANNELS).contains(&reader.channels())).map(|reader| {
            let length = reader.ring_length().max(1);
            let back = ((reader.rate() as f64 * (wbs_common::now_seconds() - since + BEFORE_SECONDS).clamp(0.0, BACK_SECONDS)) as usize).min(length / 2);
            let at = (reader.head().unwrap_or(0) + length - back) % length;
            (reader, at)
        });
        let rate = voice.as_ref().map_or(48_000, |opened| opened.0.rate());
        Voice { flow: flow.into(), said, voice, to_16_kilohertz: To16Kilohertz::new(rate), cutter: Cutter::default() }
    }
    /// Reads what is new. Gives the phrases that ended.
    fn read(&mut self) -> Vec<Phrase> {
        let mut out = Vec::new();
        let Some((reader, cursor)) = self.voice.as_mut() else { return out };
        let length = reader.ring_length().max(1);
        let Some(head) = reader.head() else { return out };
        let mut left = (head + length - *cursor) % length;
        if left > length / 5 * 4 {
            (*cursor, left) = ((head + length - MAXIMUM_BLOCK) % length, MAXIMUM_BLOCK);
        }
        while left > 0 {
            let count = left.min(MAXIMUM_BLOCK);
            let block = reader.read(*cursor, count);
            *cursor = (*cursor + count) % length;
            left -= count;
            let scale = 1.0 / block.len().max(1) as f32;
            let mono: Vec<f32> = (0..block.first().map_or(0, Vec::len)).map(|index| block.iter().map(|channel| channel[index]).sum::<f32>() * scale).collect();
            let at = wbs_common::now_seconds() - left as f64 / reader.rate().max(1) as f64;
            out.extend(self.cutter.push(&self.to_16_kilohertz.push(&mono), at));
        }
        out
    }
    /// Ends the phrase that is being said: the talk is over, or goes to other people.
    pub(crate) fn end(&mut self) -> Vec<Phrase> {
        let mut out = self.read();
        out.extend(self.cutter.push(&vec![0.0; RATE * 6 / 10], wbs_common::now_seconds() + 0.6));
        self.cutter = Cutter::default();
        out
    }
}

/// Runs the C303 `kind` `n` until the Tap stops. Why: a worker process, or a thread of a Tap in one process.
pub(crate) fn run(kind: &'static str, number: u32) {
    let id = format!("{kind}{number}");
    // The row numbers start from the clock. Why: a receiver drops a number that it has seen.
    let shared = Arc::new(Mutex::new(Shared { sequence: wbs_common::now_seconds() as u32, ..Shared::default() }));
    let (sender, receiver) = std::sync::mpsc::sync_channel(16);
    {
        let (for_whisper, for_captions) = ((id.clone(), shared.clone()), (id.clone(), shared.clone()));
        wbs_plugin::spawn_named(&format!("{id}-whisper"), move || think(&for_whisper.0, &for_whisper.1, &receiver));
        wbs_plugin::spawn_named(&format!("{id}-anc"), move || send::pace(&for_captions.0, &for_captions.1));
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
        if looked.is_none_or(|looked_at| looked_at.elapsed() >= LOOK) {
            looked = Some(Instant::now());
            // No answer (its plugin starts again): it rests.
            let ear = wbs_plugin::route_get("/api/c303/ear", &format!("id={id}")).and_then(|reply| wbs_plugin::params::reply_value(&reply)).unwrap_or(Value::Null);
            let text = |key: &str| ear[key].as_str().unwrap_or_default().to_string();
            {
                let mut guard = lock(&shared);
                (guard.enable, guard.send) = (ear["enable"] == true, ear["send"] == true);
                if ear.is_object() {
                    (guard.size, guard.lang) = (text("size"), text("lang"));
                }
            }
            let talk = &ear["talk"];
            let now = talk["flow"].as_str().map(|flow| (flow.to_string(), Said {
                to: talk["to"].as_array().into_iter().flatten().filter_map(|destination| destination.as_str().map(String::from)).collect(),
                air: talk["air"] == true,
            }));
            let same = matches!((&voice, &now), (Some(current), Some((flow, said))) if current.flow == *flow && current.said == *said);
            if !same {
                // Other people, or another voice, from now on. The same voice goes on where it is.
                let goes_on = matches!((&voice, &now), (Some(current), Some((flow, _))) if current.flow == *flow);
                if let Some(old) = voice.as_mut() {
                    let phrases = old.end();
                    hand(&sender, &shared, &old.said, phrases);
                }
                match (now, &mut voice) {
                    (Some((_, said)), Some(current)) if goes_on => current.said = said,
                    (Some((flow, said)), slot) => *slot = Some(Voice::open(&flow, said, talk["since"].as_f64().unwrap_or(f64::MAX))),
                    (None, slot) => *slot = None,
                }
            } else if let Some(current) = voice.as_mut().filter(|candidate| candidate.voice.is_none()) {
                *current = Voice::open(&current.flow.clone(), current.said.clone(), wbs_common::now_seconds()); // Its flow was not there yet.
            }
            report(&id, &shared, &mut told);
        }
        if let Some(current) = voice.as_mut() {
            lock(&shared).last = Some(Instant::now());
            let phrases = current.read();
            hand(&sender, &shared, &current.said, phrases);
        }
        std::thread::sleep(if voice.is_some() { READ } else { REST });
    }
}

/// Gives the phrases to the recognizer. One that finds no place is lost, and counted: the newest words count.
fn hand(sender: &SyncSender<(Said, Phrase)>, shared: &Mutex<Shared>, said: &Said, phrases: Vec<Phrase>) {
    for phrase in phrases {
        if let Err(TrySendError::Full(_)) = sender.try_send((said.clone(), phrase)) {
            lock(shared).live.dropped += 1;
        }
    }
}

/// Reports the state and the new rows when one changed, and each 2 seconds. Why: the face shows them.
fn report(id: &str, shared: &Mutex<Shared>, told: &mut (Value, Instant)) {
    let (live, rows) = { let mut guard = lock(shared); (json!(guard.live), std::mem::take(&mut guard.rows)) };
    if rows.is_empty() && live == told.0 && told.1.elapsed() < Duration::from_secs(2) {
        return;
    }
    let body = json!({"id": id, "live": live, "rows": rows}).to_string();
    if !matches!(wbs_plugin::route_post("/api/c303/heard", &body), Some(Ok(_))) {
        // Its plugin is away (a roll): the rows go with the next report.
        let mut guard = lock(shared);
        let newer = std::mem::replace(&mut guard.rows, rows);
        guard.add_rows(newer);
        return;
    }
    *told = (live, Instant::now());
}

/// The recognizer: loads the model at the first phrase, writes each phrase down, and lets the model go after KEEP.
fn think(id: &str, shared: &Mutex<Shared>, receiver: &Receiver<(Said, Phrase)>) {
    let pool = pool(THREADS);
    let mut ear: Option<(String, Ear)> = None;
    let mut retry: Option<Instant> = None;
    let mut held: Option<(Said, Phrase)> = None;
    let set = |state: State| lock(shared).live.state = state;
    while !wbs_common::is_shutting_down() {
        let (enable, size, lang, busy) = { let guard = lock(shared); (guard.enable, guard.size.clone(), guard.lang.clone(), guard.last.is_some_and(|last| last.elapsed() < KEEP)) };
        if !enable || !busy {
            (ear, held, retry) = (None, None, None);
            while receiver.try_recv().is_ok() {}
            let mut guard = lock(shared);
            (guard.live.state, guard.live.error) = (if enable { State::Ready } else { State::Off }, String::new());
            drop(guard);
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let model = Model::of(&size, &lang);
        let key = format!("{}|{lang}", model.name());
        if ear.as_ref().is_none_or(|(loaded_key, _)| *loaded_key != key) {
            ear = None;
            if retry.is_some_and(|retried| retried.elapsed() < Duration::from_secs(20)) {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let go = || { let guard = lock(shared); guard.enable && guard.size == size && guard.lang == lang };
            let got = (|| {
                if !model.here() {
                    set(State::Download);
                    model.fetch(&go, &|progress| lock(shared).live.progress = progress)?;
                }
                set(State::Loading);
                Ear::load(&model.directory(), &lang)
            })();
            match got {
                Ok(loaded) => {
                    wbs_log::information("c303", &format!("{id}: its own whisper-{} is loaded", model.name()));
                    lock(shared).live.error.clear();
                    (ear, retry) = (Some((key, loaded)), None);
                }
                Err(_) if !go() => {}
                Err(error) => {
                    wbs_log::warn("c303", &format!("{id}: {error}"));
                    let mut guard = lock(shared);
                    (guard.live.state, guard.live.error) = (State::Error, error);
                    retry = Some(Instant::now());
                }
            }
            continue;
        }
        set(State::Listening);
        let (said, mut phrase) = match held.take().map(Ok).unwrap_or_else(|| receiver.recv_timeout(Duration::from_millis(200))) {
            Ok(received) => received,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => return,
        };
        // What waits already goes with it, when it was said to the same people. Why: it catches up.
        while phrase.pcm.len() < RATE * CATCH_SECONDS {
            match receiver.try_recv() {
                Ok((other_said, next)) if other_said == said => phrase.join(next),
                Ok(received) => {
                    held = Some(received);
                    break;
                }
                Err(_) => break,
            }
        }
        set(State::Writing);
        let Some((_, loaded)) = ear.as_mut() else { continue };
        let text = match &pool {
            Some(thread_pool) => thread_pool.install(|| loaded.hear(&phrase.pcm)),
            None => loaded.hear(&phrase.pcm),
        };
        match text {
            Ok(written) if !written.is_empty() && lock(shared).enable => wrote(id, shared, &said, &phrase, &written),
            Ok(_) => {}
            Err(error) => lock(shared).live.error = error,
        }
    }
}

/// Takes a written phrase: into the rows, to the people talked to, and on the air.
fn wrote(id: &str, shared: &Mutex<Shared>, said: &Said, phrase: &Phrase, text: &str) {
    let rows: Vec<types::C303Row> = {
        let mut guard = lock(shared);
        guard.live.lag_seconds = ((wbs_common::now_seconds() - phrase.end) * 10.0).round() / 10.0;
        guard.live.error.clear();
        let rows: Vec<_> = timed(phrase.at, phrase.end, text).into_iter().map(|(at, end, text)| {
            guard.sequence = guard.sequence.wrapping_add(1);
            types::C303Row { sequence: guard.sequence, at, end, text, to: said.to.clone(), air: said.air }
        }).collect();
        guard.add_rows(rows.clone());
        rows
    };
    if said.air {
        send::say(id, &rows);
    }
    if !said.to.is_empty() {
        // The chat room writes it as ANC (ancillary data), marked SPOKEN and TO: only the people talked to show it.
        let body = json!({"say": {"id": id, "to": said.to, "text": text}});
        if let Some(Err(error)) = wbs_plugin::route_post("/api/anc", &body.to_string()) {
            lock(shared).live.error = format!("to the panels: {error}");
        }
    }
}
