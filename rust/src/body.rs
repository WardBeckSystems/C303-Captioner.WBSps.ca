// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The typed POST /api/c303 body and its parse (XTM.WBSps.ca#22). The whole body is read before anything changes.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};
use wbs_speech::{LANGUAGES, SIZES};

/// The POST /api/c303 body.
#[derive(Serialize, JsonSchema, Debug, PartialEq, Clone, Default)]
pub struct C303Post {
    /// Whose C303: stn1 … 8, pnl1 … 8, line1 … 8, or all.
    pub id: String,
    /// CAPTION on or off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable: Option<bool>,
    /// The captions on the air to the network too (ST 2110-40). Turrets only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send: Option<bool>,
    /// The model: tiny, base or small.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// The language that is spoken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Take the rows away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clear: Option<bool>,
}

/// Reads a POST body, whole, before anything changes.
pub fn parse(object: &Map<String, Value>) -> Result<C303Post, String> {
    let flag = |key: &str| object.get(key).map(|value| value.as_bool().ok_or(format!("{key} must be true or false"))).transpose();
    let one = |key: &str, of: &[&str]| match object.get(key) {
        None => Ok(None),
        Some(value) => value.as_str().filter(|text| of.contains(text)).map(|text| Some(text.to_string())).ok_or(format!("{key} must be one of {}", of.join(", "))),
    };
    let id = object.get("id").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
    if id != "all" && crate::split(&id).is_none() {
        return Err("id must be stn1 … 8, pnl1 … 8, line1 … 8 or all".into());
    }
    let typed = C303Post { id, enable: flag("enable")?, send: flag("send")?, size: one("size", &SIZES)?, lang: one("lang", &LANGUAGES)?, clear: flag("clear")? };
    if typed.send == Some(true) && typed.id != "all" && !typed.id.starts_with("stn") {
        return Err("SEND is for the turrets: a panel or a line is never on the air".into());
    }
    Ok(typed)
}
