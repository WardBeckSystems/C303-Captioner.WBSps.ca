// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The typed GET /api/c303 reply (XTM.WBSps.ca#22: one typed state schema for the faces and the crates).
//!
//! Why: the C303 faces and the C304 remotes read it. These structs give its JSON (JavaScript Object Notation) Schema (`rust/schema/c303.schema.json`,
//! written by the test `schema_is_current`), and the XTM (Ward-Beck XTM console) makes the TypeScript types from that file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a C303 does now.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// CAPTION is off.
    Off,
    /// CAPTION is on and nobody talks.
    #[default]
    Ready,
    Download,
    Loading,
    Listening,
    Writing,
    Error,
}

/// One caption row: a CEA-608 row of at most 32 characters.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
pub struct C303Row {
    #[serde(rename = "seq")]
    pub sequence: u32,
    /// When it was said, unix seconds on the Tap's clock, and when its last word was said.
    pub at: f64,
    pub end: f64,
    pub text: String,
    /// The people of the intercom that it was said to (stn2, pnl1 …).
    pub to: Vec<String>,
    /// It was said on the air (the turret's `MIC` key was ON): it is in the captions.
    pub air: bool,
}

/// What the worker of a C303 tells about itself.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub state: State,
    /// How much of the model is downloaded, 0 to 1 (while `state` is download).
    pub progress: f64,
    /// How long after its last word the last phrase was written, seconds.
    #[serde(rename = "lag_s")]
    pub lag_seconds: f64,
    /// The phrases that it had no time for.
    pub dropped: u64,
    /// The rows that were lost because their page service was away too long.
    #[serde(default)]
    pub rows_lost: u64,
    /// The MXL (Media eXchange Layer) data flow of the captions on the air ("" before the first one).
    pub anc_flow: String,
    /// The ST 2110-40 packets sent.
    pub sent: u64,
    /// The last error ("" for none).
    pub error: String,
}

/// One C303.
#[derive(Serialize, JsonSchema)]
pub struct C303 {
    /// Whose it is: stn1 … 8 (M7886 turrets), pnl1 … 8 (M7880 panels), line1 … 8.
    pub id: String,
    pub enable: bool,
    /// SEND: the captions on the air also go to the network (ST 2110-40). Turrets only.
    pub send: bool,
    /// The model: tiny, base or small.
    pub size: String,
    pub lang: String,
    #[serde(flatten)]
    pub live: Live,
    /// It hears its talker now.
    pub talking: bool,
    /// The talker is on the air now.
    pub air: bool,
    /// Where SEND sends: 239.40.<host octet 4>.<10 + n>:5040 ("" for a panel or a line).
    #[serde(rename = "dest")]
    pub destination: String,
    /// The last rows, oldest first.
    pub rows: Vec<C303Row>,
}

/// A model that a C303 can use.
#[derive(Serialize, JsonSchema)]
pub struct C303Model {
    /// tiny, base or small.
    pub size: String,
    /// The size of the download, MB.
    pub mb: u32,
    /// It is on this machine already (for English).
    pub here: bool,
}

/// The GET /api/c303 reply.
#[derive(Serialize, JsonSchema)]
pub struct C303Reply {
    pub units: Vec<C303>,
    pub models: Vec<C303Model>,
    /// The languages to choose from.
    pub langs: Vec<String>,
    /// Why this Tap may not transmit ("" when it may).
    pub refused: String,
}
