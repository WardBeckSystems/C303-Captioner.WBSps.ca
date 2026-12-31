// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The captions on the air of one turret: each row as ancillary data, under the announcer's name.
//!
//! - A timed record (DID (Data Identifier) 50 / SDID (Secondary Data Identifier) 02): SENDER, `SEQ` (the sequence), TIME (when the row was said), NAME (the announcer), TEXT.
//! - The CEA-608 pairs of the row in a CDP (Caption Distribution Packet; DID 61 / SDID 01), 25 a second.
//! - Both go to an MXL (Media eXchange Layer) data flow on this machine, and while SEND is on to 239.40.<octet 4>.<10 + n>:5040.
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
use wbs_anc_wire::{grain_of, out_socket, st2110_40 as anc, TimedRecord, DEFAULT_PORT, FPS, PAYLOAD_TYPE};
use wbs_plugin::services;
use wbs_rackio::lock;

/// The pace: one CDP of 25 a second.
const TICK: Duration = Duration::from_millis(40);
/// What waits to go out, by C303. Why: a Tap in one process runs them all in this process.
static QUEUES: Mutex<BTreeMap<String, Queue>> = Mutex::new(BTreeMap::new());

/// Gives the group of a turret's captions: 239.40.<host octet 4>.11 … .18. None: a panel or a line is never on the air.
pub(crate) fn group(id: &str) -> Option<Ipv4Addr> {
    match split(id) {
        Some(("stn", n)) => Some(Ipv4Addr::new(239, 40, wbs_net::host_ip_version_4().octets()[3], 10 + n as u8)),
        _ => None,
    }
}
/// Gives where it sends: the group, or this machine in WBS_DRY_RUN.
fn destination(group: Ipv4Addr) -> Ipv4Addr {
    if wbs_common::dry_run() { Ipv4Addr::LOCALHOST } else { group }
}
/// Gives the address as text.
pub(crate) fn destination_text(group: Ipv4Addr) -> String {
    format!("{}:{DEFAULT_PORT}", destination(group))
}
/// Gives the sender id of a C303, the same after a restart.
fn sender(id: &str) -> u32 {
    wbs_sdp::fnv(&format!("c303-{id}-{}", wbs_net::host_ip_version_4())).max(1)
}
/// Gives the plain name of a talker: ANNOUNCER 3, PANEL 1, LINE 2.
pub(crate) fn who(id: &str) -> String {
    split(id).map_or_else(String::new, |(kind, number)| format!("{} {number}", match kind { "stn" => "ANNOUNCER", "pnl" => "PANEL", _ => "LINE" }))
}
/// Gives the name of a talker: the one that the user gave them on the INTERCOM, else the plain one. It is one line of
/// at most 64 characters. Why: it goes into a record of the captions.
pub(crate) fn name(id: &str, names: &Value) -> String {
    let given: String = names[id.to_ascii_uppercase()].as_str().unwrap_or_default().chars().map(|character| if character.is_control() { ' ' } else { character }).take(64).collect();
    if given.trim().is_empty() { who(id) } else { given.trim().to_string() }
}
/// Asks the STATEBASE for the names of the INTERCOM.
fn names() -> Value {
    wbs_plugin::route_get("/api/statebase", "").and_then(|reply| wbs_plugin::params::reply_value(&reply)).map(|value| value["values"]["xtm.coms.names"].clone()).unwrap_or(Value::Null)
}

/// Queues rows to go out.
pub(crate) fn say(id: &str, rows: &[C303Row]) {
    let name = name(id, &names());
    let mut guard = lock(&QUEUES);
    let queue = guard.entry(id.into()).or_default();
    for row in rows {
        queue.push(TimedRecord { sender: sender(id), sequence: row.sequence, time_milliseconds: (row.at * 1000.0).round().max(0.0) as u64, name: name.clone(), text: row.text.clone() });
    }
}

/// The loop of one C303: sends what waits.
pub(crate) fn pace(id: &str, shared: &Mutex<Shared>) {
    let Some(group) = group(id) else { return };
    let key = format!("c303-{id}:{}", wbs_net::host_ip_version_4());
    let label = format!("C303 {} CAPTIONS", who(id));
    let (mut sequence, mut socket) = (0u16, None);
    while !wbs_common::is_shutting_down() {
        std::thread::sleep(TICK);
        let (enable, send) = { let guard = lock(shared); (guard.enable, guard.send) };
        let packets = {
            let mut guard = lock(&QUEUES);
            match guard.get_mut(id) {
                Some(queue) if !enable => {
                    queue.clear();
                    continue;
                }
                Some(queue) if !queue.is_empty() => queue.tick(),
                _ => Vec::new(),
            }
        };
        if packets.is_empty() {
            continue;
        }
        if services::mxl_sdk().sdk_loaded() {
            let result = services::mxl_sdk().data_write(&key, &label, &grain_of(&packets));
            let mut guard = lock(shared);
            match result {
                Ok(flow_id) => guard.live.anc_flow = flow_id,
                Err(error) => guard.live.error = error,
            }
        }
        if !send || wbs_common::profile::refuse_transmit().is_some() {
            continue;
        }
        if socket.is_none() {
            socket = out_socket().map_err(|error| lock(shared).live.error = format!("socket: {error}")).ok();
        }
        if let Some(bound_socket) = &socket {
            let timestamp = ((wbs_common::current_tai_nanoseconds() as u128 * 90_000 / 1_000_000_000) & 0xFFFF_FFFF) as u32;
            let mut packet = anc::rtp_header(true, PAYLOAD_TYPE, sequence, timestamp, sender(id)).to_vec();
            packet.extend_from_slice(&anc::payload(0, 0, &packets));
            sequence = sequence.wrapping_add(1);
            match bound_socket.send_to(&packet, SocketAddrV4::new(destination(group), DEFAULT_PORT)) {
                Ok(_) => lock(shared).live.sent += 1,
                Err(error) => lock(shared).live.error = format!("send to {}: {error}", destination_text(group)),
            }
        }
    }
}

/// Gives the SDP (Session Description Protocol) of a turret's captions (ST 2110-40).
fn sdp(group: Ipv4Addr, title: &str) -> String {
    let host = wbs_net::host_ip_version_4();
    let session = wbs_sdp::fnv(&format!("c303{group}{DEFAULT_PORT}"));
    let reference_clock = wbs_net::reference_clock(services::aoip().ptp_leader());
    format!(
        "v=0\r\no=- {session} 1 IN IP4 {host}\r\ns={title}\r\ni=Ward-Beck C303 closed captions of an announcer: speech to text as timed ST 2110-40 ancillary data and CEA-608\r\n\
         c=IN IP4 {group}/32\r\nt=0 0\r\na=clock-domain:PTPv2 0\r\nm=video {DEFAULT_PORT} RTP/AVP {PAYLOAD_TYPE}\r\nc=IN IP4 {group}/32\r\n\
         a=source-filter: incl IN IP4 {group} {host}\r\na=rtpmap:{PAYLOAD_TYPE} smpte291/90000\r\na=fmtp:{PAYLOAD_TYPE} DID_SDID={{0x61,0x01}};DID_SDID={{0x50,0x02}};exactframerate={FPS}\r\n\
         a=ts-refclk:{reference_clock}\r\na=mediaclk:direct=0\r\n"
    )
}

/// Makes the announcements to Discovery current: one for each turret that is on with SEND on.
pub(crate) fn announce() {
    let on: Vec<String> = if wbs_common::profile::refuse_transmit().is_some() { Vec::new() } else { lock(units()).iter().filter(|unit| unit.enable && unit.send).map(|unit| unit.id.clone()).collect() };
    let all = if on.is_empty() { Value::Null } else { names() };
    let host = wbs_sdp::host_name().to_uppercase();
    let outputs = on.iter().filter_map(|id| group(id).map(|group_address| {
        let title = format!("{host} {} CAPTIONS", name(id, &all));
        json!({"id": format!("anc-c303-{id}"), "name": title, "from": "", "src": "C303", "sdp": sdp(group_address, &title), "sap": true, "ravenna": false, "nmos": false})
    })).collect();
    services::discovery().put_owned("c303", outputs);
}
