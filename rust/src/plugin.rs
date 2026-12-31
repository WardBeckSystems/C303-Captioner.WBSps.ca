// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plugs the C303s into the Tap: the routes, the devices and the parameters; or, in a worker process, one C303 only.

use wbs_plugin::reply::{loads_object, query_value};
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The C303 plugin. Why: the Tap host routes /api/c303 to it.
struct C303Plugin;

impl Plugin for C303Plugin {
    wbs_plugin::endpoints!();
    fn name(&self) -> &'static str {
        "c303"
    }
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    /// Answers GET /api/c303, and GET /api/c303/ear (a worker asks for its talker).
    fn get(&self, path: &str, query: &str) -> Option<RouteResult> {
        match path {
            "/api/c303" => Some(Ok(json_reply(&crate::status()))),
            "/api/c303/ear" => Some(Ok(json_reply(&crate::api::ear(&query_value(query, "id").unwrap_or_default())))),
            _ => None,
        }
    }
    /// Answers POST /api/c303, and POST /api/c303/heard (the report of a worker).
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/c303" => Some(loads_object(body).and_then(|object| crate::post(&object)).map(|value| json_reply(&value))),
            "/api/c303/heard" => {
                crate::api::heard(&serde_json::from_str(body).unwrap_or_default());
                Some(Ok(wbs_plugin::Reply::Empty(204)))
            }
            _ => None,
        }
    }
}

/// Plugs the C303s into the host, and starts them 3 seconds later, when the MXL (Media eXchange Layer) engine is up.
pub fn plug() {
    // A worker process of a split Tap runs one C303 only: no route, no parameter. The c303 process has them.
    if let Some((kind, number)) = wbs_plugin::process::worker() {
        if let Some(known) = crate::KINDS.iter().find(|candidate| **candidate == kind) {
            wbs_plugin::spawn_named(&format!("c303-{kind}{number}"), move || crate::worker::run(known, number));
        }
        return;
    }
    wbs_plugin::register(&C303Plugin);
    wbs_plugin::params::declare(parameters());
    // A transmitter that is on works with no page open (SEND); else the captioners sleep with the Tap.
    wbs_common::demand::provide("c303", || crate::units().try_lock().ok().map(|guard| guard.iter().any(|unit| unit.enable && unit.send)));
    wbs_plugin::spawn_named("c303-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the parameters for the registry: c303/stn3/enable …. Why: IS-12, the API (Application Programming Interface) card and LOGIC read and set them.
pub fn parameters() -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    const MODULE: &str = "c303";
    const ENDPOINT: &str = "/api/c303";
    let mut out = Vec::new();
    for (index, unit) in wbs_rackio::lock(crate::units()).iter().enumerate() {
        let (id, label) = (&unit.id, format!("C303 {}", crate::send::who(&unit.id)));
        out.push(Parameter::boolean(MODULE, format!("c303/{id}/enable"), format!("{label} · CAPTION")).read(ENDPOINT, format!("/units/{index}/enable")).write(ENDPOINT, format!(r#"{{"id": "{id}", "enable": $v}}"#)));
        if id.starts_with("stn") {
            out.push(Parameter::boolean(MODULE, format!("c303/{id}/send"), format!("{label} · SEND")).read(ENDPOINT, format!("/units/{index}/send")).write(ENDPOINT, format!(r#"{{"id": "{id}", "send": $v}}"#)).on_air());
        }
    }
    out
}
