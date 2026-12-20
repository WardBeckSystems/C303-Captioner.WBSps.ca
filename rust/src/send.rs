// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The captions on the air of one turret: each row as ancillary data, under the announcer's name.
//!
//! - A timed record (DID 50 / SDID 02): SENDER, SEQ, TIME (when the row was said), NAME (the announcer), TEXT.
//! - The CEA-608 pairs of the row in a CDP (DID 61 / SDID 01), 25 a second.
//! - Both go to an MXL data flow on this machine, and while SEND is on to 239.40.<octet 4>.<10 + n>:5040.
//!
//! Why a separate file: the sender keeps its own pace. Used by: worker.rs (in the worker), api.rs and watch.rs (the
//! announcement, in the plugin).

use crate::{split, types::C303Row, units, worker::Shared};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Mutex;
use std::time::Duration;
use wbs_anc_wire::queue::Queue;
use wbs_anc_wire::{grain_of, out_socket, st2110_40 as anc, TimedRecord, DEFAULT_PORT, FPS, PT};
use wbs_plugin::services;
use wbs_rackio::lock;

/// The pace: one CDP of 25 a second.
const TICK: Duration = Duration::from_millis(40);
/// What waits to go out, by C303. Why: a Tap in one process runs them all in this process.
static QUEUES: Mutex<BTreeMap<String, Queue>> = Mutex::new(BTreeMap::new());

/// Gives the group of a turret's captions: 239.40.<host octet 4>.11 … .18. None: a panel or a line is never on the air.
pub(crate) fn group(id: &str) -> Option<Ipv4Addr> {
    match split(id) {
        Some(("stn", n)) => Some(Ipv4Addr::new(239, 40, wbs_net::host_v4().octets()[3], 10 + n as u8)),
        _ => None,
    }
}
/// Gives where it sends: the group, or this machine in WBS_DRY_RUN.
fn dest(group: Ipv4Addr) -> Ipv4Addr {
    if wbs_common::dry_run() { Ipv4Addr::LOCALHOST } else { group }
}
/// Gives the address as text.
pub(crate) fn dest_text(group: Ipv4Addr) -> String {
    format!("{}:{DEFAULT_PORT}", dest(group))
}
/// Gives the sender id of a C303, the same after a restart.
fn sender(id: &str) -> u32 {
    wbs_sdp::fnv(&format!("c303-{id}-{}", wbs_net::host_v4())).max(1)
}
/// Gives the plain name of a talker: ANNOUNCER 3, PANEL 1, LINE 2.
pub(crate) fn who(id: &str) -> String {
    split(id).map_or_else(String::new, |(k, n)| format!("{} {n}", match k { "stn" => "ANNOUNCER", "pnl" => "PANEL", _ => "LINE" }))
}
/// Gives the name of a talker: the one that the user gave them on the INTERCOM, else the plain one.
fn name(id: &str, names: &Value) -> String {
    names[id.to_ascii_uppercase()].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| who(id), String::from)
}
/// Asks the STATEBASE for the names of the INTERCOM.
fn names() -> Value {
    wbs_plugin::route_get("/api/statebase", "").and_then(|r| wbs_plugin::params::reply_value(&r)).map(|v| v["values"]["xtm.coms.names"].clone()).unwrap_or(Value::Null)
}

/// Queues rows to go out.
pub(crate) fn say(id: &str, rows: &[C303Row]) {
    let name = name(id, &names());
    let mut g = lock(&QUEUES);
    let q = g.entry(id.into()).or_default();
    for r in rows {
        q.push(TimedRecord { sender: sender(id), sequence: r.seq, time_milliseconds: (r.at * 1000.0).round().max(0.0) as u64, name: name.clone(), text: r.text.clone() });
    }
}

/// The loop of one C303: sends what waits.
pub(crate) fn pace(id: &str, sh: &Mutex<Shared>) {
    let Some(group) = group(id) else { return };
    let key = format!("c303-{id}:{}", wbs_net::host_v4());
    let label = format!("C303 {} CAPTIONS", who(id));
    let (mut seq, mut sock) = (0u16, None);
    while !wbs_common::is_shutting_down() {
        std::thread::sleep(TICK);
        let (enable, send) = { let g = lock(sh); (g.enable, g.send) };
        let pkts = {
            let mut g = lock(&QUEUES);
            match g.get_mut(id) {
                Some(q) if !enable => {
                    q.clear();
                    continue;
                }
                Some(q) if !q.is_empty() => q.tick(),
                _ => Vec::new(),
            }
        };
        if pkts.is_empty() {
            continue;
        }
        if services::mxl_sdk().sdk_loaded() {
            let res = services::mxl_sdk().data_write(&key, &label, &grain_of(&pkts));
            let mut g = lock(sh);
            match res {
                Ok(id) => g.live.anc_flow = id,
                Err(e) => g.live.error = e,
            }
        }
        if !send || wbs_common::profile::refuse_transmit().is_some() {
            continue;
        }
        if sock.is_none() {
            sock = out_socket().map_err(|e| lock(sh).live.error = format!("socket: {e}")).ok();
        }
        if let Some(s) = &sock {
            let ts = ((wbs_common::current_tai_ns() as u128 * 90_000 / 1_000_000_000) & 0xFFFF_FFFF) as u32;
            let mut p = anc::rtp_header(true, PT, seq, ts, sender(id)).to_vec();
            p.extend_from_slice(&anc::payload(0, 0, &pkts));
            seq = seq.wrapping_add(1);
            match s.send_to(&p, SocketAddrV4::new(dest(group), DEFAULT_PORT)) {
                Ok(_) => lock(sh).live.sent += 1,
                Err(e) => lock(sh).live.error = format!("send to {}: {e}", dest_text(group)),
            }
        }
    }
}

/// Gives the SDP of a turret's captions (ST 2110-40).
fn sdp(group: Ipv4Addr, title: &str) -> String {
    let host = wbs_net::host_v4();
    let sess = wbs_sdp::fnv(&format!("c303{group}{DEFAULT_PORT}"));
    let refclk = wbs_net::refclk(services::aoip().ptp_leader());
    format!(
        "v=0\r\no=- {sess} 1 IN IP4 {host}\r\ns={title}\r\ni=Ward-Beck C303 closed captions of an announcer: speech to text as timed ST 2110-40 ancillary data and CEA-608\r\n\
         c=IN IP4 {group}/32\r\nt=0 0\r\na=clock-domain:PTPv2 0\r\nm=video {DEFAULT_PORT} RTP/AVP {PT}\r\nc=IN IP4 {group}/32\r\n\
         a=source-filter: incl IN IP4 {group} {host}\r\na=rtpmap:{PT} smpte291/90000\r\na=fmtp:{PT} DID_SDID={{0x61,0x01}};DID_SDID={{0x50,0x02}};exactframerate={FPS}\r\n\
         a=ts-refclk:{refclk}\r\na=mediaclk:direct=0\r\n"
    )
}

/// Makes the announcements to Discovery current: one for each turret that is on with SEND on.
pub(crate) fn announce() {
    let on: Vec<String> = if wbs_common::profile::refuse_transmit().is_some() { Vec::new() } else { lock(units()).iter().filter(|u| u.enable && u.send).map(|u| u.id.clone()).collect() };
    let all = if on.is_empty() { Value::Null } else { names() };
    let host = wbs_sdp::host_name().to_uppercase();
    let outs = on.iter().filter_map(|id| group(id).map(|g| {
        let title = format!("{host} {} CAPTIONS", name(id, &all));
        json!({"id": format!("anc-c303-{id}"), "name": title, "from": "", "src": "C303", "sdp": sdp(g, &title), "sap": true, "ravenna": false, "nmos": false})
    })).collect();
    services::discovery().put_owned("c303", outs);
}
