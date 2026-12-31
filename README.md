# C303 Captioning Module

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### C303 Captioning Module

```mermaid
flowchart LR
    C303__talk[["TALK WATCH"]]
    C303__enable{{"CAPTION ON"}}
    C303__voice(["TALKER FLOW"])
    C303__mono(("MONO SUM"))
    C303__resample["RESAMPLE 16K"]
    C303__cutter>"PHRASE CUT"]
    C303__phrases[("PHRASE QUEUE")]
    C303__mel["LOG MEL"]
    C303__encoder["WHISPER ENCODER"]
    C303__decoder["WHISPER DECODER"]
    C303__sure["CONFIDENCE GATE"]
    C303__rows["TIMED ROWS"]
    C303__store[("CAPTION ROWS")]
    C303__panels(["TO PANELS"])
    C303__queue[("CAPTION QUEUE")]
    C303__packets["ANC PACKETS"]
    C303__mxl(["MXL DATA FLOW"])
    C303__send{{"ST 2110-40 SEND"}}
    C303__network(["ANC MULTICAST"])
    C303__talk -.-> C303__enable
    C303__enable -.-> C303__voice
    C303__talk -.-> C303__voice
    C303__voice --> C303__mono
    C303__mono --> C303__resample
    C303__resample --> C303__cutter
    C303__cutter --> C303__phrases
    C303__phrases --> C303__mel
    C303__mel --> C303__encoder
    C303__encoder --> C303__decoder
    C303__decoder --> C303__sure
    C303__sure --> C303__rows
    C303__rows --> C303__store
    C303__rows --> C303__panels
    C303__rows --> C303__queue
    C303__queue --> C303__packets
    C303__packets --> C303__mxl
    C303__packets --> C303__send
    C303__send --> C303__network
```

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **C303 Captioning Module** | WRITES DOWN WHAT ONE TALKER SAYS | [#coms-5](https://xtm.wbsps.ca/#coms-5) | new module | [wbs-c303](https://github.com/WardBeckSystems/C303-Captioner.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

Each announcer of the INTERCOM goes through a closed captioner of their own. The C303 listens to the voice at the end
of the turret's bucket (M7886, M755, M467 gate, M462B EQ, M466 compressor) and writes down what is said. The C304 is
its remote, on the terminal itself.

There are 24 C303s: one for each M7886 turret, each M7880 panel and each line.

| Module | Where | What it does |
|---|---|---|
| **C303** | The last module of each turret's bucket. A bucket each for the panels and the lines | The words, the state, MODEL, LANGUAGE, CAPTION (on or off), SEND (turrets), CLEAR |
| **C304** | A strip on the M7886 turret and the M7880 panel, also in their own windows | CAPTION of its C303, a lamp and the last words |

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

### C303 Captioning Module

#### What it is for

The C303 writes what one talker says. Use it when a person in the intercom cannot hear well, or when you need captions of an announcer on the air.

#### How it works

Each talker has a C303: each announcer, each panel and each line. The Audio Tap listens to the microphone of that talker and changes the speech to text on this computer. No sound leaves the computer. Words that go on the air are bright green. Words that go only to other people are dim, with a bar at the left. The C304 on the terminal of the talker has the same CAPTION key.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Talker screen** | Shows the name of the talker that this module hears. |
| 2 | **CAPTIONS** | Shows the last words, the newest at the bottom. |
| 3 | **WHISPER lamp** | Green while it hears the talker. Red for a fault. |
| 4 | **WHISPER** | Shows the state: READY, LISTENING, WRITING, LOADING, LOAD with a % for the download, or FAULT. |
| 5 | **MODEL** | Selects TINY, BASE or SMALL. A larger model hears better and needs more of the computer. The list gives its size in MB. |
| 6 | **LANGUAGE** | Selects the language that the talker speaks. |
| 7 | **CAPTION** | Turns the captions on or off. The key lights while it is on. It starts off. |
| 8 | **SEND** | Sends the captions that go on the air to the network, as SMPTE ST 2110-40. Only the modules of the announcers have this key. |
| 9 | **CLEAR** | Takes the words away. |

#### How to read what a talker says

1. Find the C303 with the name of the talker.
2. Click LANGUAGE and pick the spoken language.
3. Push CAPTION until it lights.
4. Wait until WHISPER shows READY.
5. Ask the talker to speak and read CAPTIONS.

**Result:** The words come into CAPTIONS a short time after the speech.

#### How to send the captions of an announcer to the network

1. Push CAPTION on the C303 of the announcer.
2. Push SEND until it lights.
3. Open the ANC bucket and set the SOURCE of the M5040R to this stream.

**Result:** The M5040R shows the captions of the announcer.

#### How to get better words

1. Click MODEL and pick the next larger model.
2. Wait while WHISPER shows LOAD and a %.
3. Ask the talker to speak again.

**Result:** The captions have fewer wrong words, but the computer works harder.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| WHISPER shows LOAD and a % for a long time. | The model comes from the internet the first time, up to about 1000 MB. | Wait, or pick TINY, which is smaller. |
| Phrases are missing. | The computer is too slow for this model. | Pick a smaller model at MODEL. |
| The words make no sense. | LANGUAGE is not the language that the talker speaks. | Click LANGUAGE and pick the correct one. |
| The screens show NO TAP. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap. |
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the C303 Captioning Module" height="560">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: COMS in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number C303 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#coms-5](https://xtm.wbsps.ca/#coms-5). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

1. SET CAPTION on. Its key lights.
2. PICK the spoken language at LANGUAGE.
3. WATCH the lamp at WHISPER while they talk.
4. WATCH CAPTIONS fill with the words.
<!-- /made:use -->

In the XTM, open INTERCOM. The C303 of a turret is the last module of its bucket. The C303s of the panels are in CC
PANELS, and those of the lines in CC LINES. CAPTION starts off: each user turns their own on (here or on the C304 of their terminal) when they want the words, and off again, so a Whisper runs only where it is asked for.

## Controls

| Control | What it does |
|---|---|
| Top screen | The name of the talker |
| CAPTIONS | The last words, the newest at the foot. Bright green: on the air. Dim, with a bar at the left: only to the people talked to |
| WHISPER | The state: READY, LISTENING, WRITING, LOADING, LOAD % (the download), FAULT. The lamp is green while it hears a talker, red for a fault |
| MODEL | TINY, BASE or SMALL. A larger model hears better and works harder |
| LANGUAGE | The language that is spoken |
| CAPTION | Speech to text on or off. The C304 on the turret or the panel has the same key |
| SEND | Turrets only: the captions on the air go to the network too |
| CLEAR | Takes the words away |

## Ins and outs

<!-- made:io -->
In: audio; out: data only, no audio.

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `c303/stn1/enable` is `GetC303Stn1Enable` and `SetC303Stn1Enable`; by OSC, the address `/c303/stn1/enable`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/c303`**: every C303: its settings, its state, its last rows

```json
{
  "units": [
    {
      "id": "stn1",
      "enable": true,
      "send": false,
      "size": "base",
      "lang": "en",
      "…": "11 more keys"
    },
    "… 23 more"
  ],
  "models": [{ "size": "tiny", "mb": 151, "here": false }, "… 2 more"],
  "langs": ["en", "fr", "… 10 more"],
  "refused": ""
}
```

**`POST /api/c303`**. The answer is the new state, as `GET` gives it.

```jsonc
{"id":"stn1","enable":true}
{"id":"stn1","send":false}
```

**`GET /api/c303/ear`**

**`POST /api/c303/heard`**: the report of a worker
<!-- /made:api -->

```
GET  /api/c303    {units: [{id, enable, send, size, lang, state, talking, air, lag_s, dropped, rows_lost, error, rows, …}], models, langs, refused}
POST /api/c303    {"id": "stn3", "enable": true} | {"id": "stn3", "send": true} | {"id": "pnl1", "size": "small"}
                  | {"id": "line2", "lang": "fr"} | {"id": "all", "enable": false} | {"id": "stn3", "clear": true}
```

- `id`: `stn1` … `stn8` (turrets), `pnl1` … `pnl8` (panels), `line1` … `line8`.
- `id` `all` changes each C303. SEND then changes only the turrets.
- `size` is `tiny`, `base` or `small`. `lang` is one of the `langs` of the reply.
- A wrong body changes nothing. The reply gives the reason.
- The Tap refuses `"send": true` when its profile does not let it transmit (`refused` in the reply).
- The settings are in `c303.json` beside the Tap's log.
- Each CAPTION and SEND is a parameter of the Tap (`c303/stn3/enable`), so IS-12, LOGIC and the API card have it.

The workers of the C303s use two more paths:

```
GET  /api/c303/ear?id=stn3   {enable, send, size, lang, talk: {flow, to, air, since} | null}
POST /api/c303/heard         {"id": "stn3", "live": {…}, "rows": […]}   → 204, no content
```

The speech library (`wbs-speech`) and the ANC wire format are in
[ANC.WBSps.ca](https://github.com/WardBeckSystems/M5040-ANC.WBSps.ca), which the M5040C uses too.

## Parameters

<!-- made:params -->
| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `c<n>/stn<m>/enable`, n = 303; m = 1 … 8 | C303 ANNOUNCER 1 · CAPTION | bool | true, false | – | – | get, set |
| `c<n>/stn<m>/send`, n = 303; m = 1 … 8 | C303 ANNOUNCER 1 · SEND | bool | true, false | – | – | get, set |
| `c<n>/pnl<m>/enable`, n = 303; m = 1 … 8 | C303 PANEL 1 · CAPTION | bool | true, false | – | – | get, set |
| `c<n>/line<m>/enable`, n = 303; m = 1 … 8 | C303 LINE 1 · CAPTION | bool | true, false | – | – | get, set |

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-c303`](https://github.com/WardBeckSystems/C303-Captioner.WBSps.ca/tree/main/rust/src)

| Public item | What it does |
|---|---|
| `fn status() -> Value` | Gives the state for GET /api/c303. |
| `fn post(object: &Map<String, Value>) -> Result<Value, String>` | Does one POST /api/c303, saves the settings and answers with the state. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives each C303 as a device. |
| `struct C303Post` (`body`) | The POST /api/c303 body. |
| `fn parse(object: &Map<String, Value>) -> Result<C303Post, String>` (`body`) | Reads a POST body, whole, before anything changes. |
| `fn plug()` | Plugs the C303s into the host, and starts them 3 seconds later, when the MXL (Media eXchange Layer) engine is up. |
| `enum State` (`types`) | What a C303 does now. |
| `struct C303Row` (`types`) | One caption row: a CEA-608 row of at most 32 characters. |
| `struct Live` (`types`) | What the worker of a C303 tells about itself. |
| `struct C303` (`types`) | One C303. |
| `struct C303Model` (`types`) | A model that a C303 can use. |
| `struct C303Reply` (`types`) | The GET /api/c303 reply. |
| `const KINDS: [&str; 3] = ["stn", "pnl", "line"]` | The three kinds of talker, and how many of each. |
| `const EACH: u32 = 8` | How many talkers of each kind. |
| `const KEEP_SECONDS: f64 = 300.0` | The seconds that a row is kept, and the most rows. |
| `const ROWS: usize = 12` | The most rows that a C303 keeps. |
| `fn split(id: &str) -> Option<(&'static str, u32)>` | Gives the kind and number of an id: "stn3" → ("stn", 3). |

### Face

| Export | File | What it is |
|---|---|---|
| `c303Html(id, name, rack)` | [web/index.ts](web/index.ts) | Gives the C303 of `id` in its slot. |
| `const c304Html` | [web/index.ts](web/index.ts) | Gives the C304 of `id`, a strip at `style` on the face of its terminal. |
| `stateOf(unit)` | [web/index.ts](web/index.ts) | Gives the state in words, its colour, and the lamp: green while it hears or writes, red for a fault. |
| `paint(root)` | [web/index.ts](web/index.ts) | Writes the state of each C303 and C304 under `root`. |
| `press(clickEvent)` | [web/index.ts](web/index.ts) | Handles a click or a key press on a C303 or a C304. |
| `api(hovered)` | [web/index.ts](web/index.ts) | Gives the API (Application Programming Interface) call of a control, for the API hover. |
| `const captioner` | [web/state.ts](web/state.ts) | The one client of the C303s. |

`data-*` handles (the code looks for them): `data-c303`, `data-c303-do`, `data-c303-lamp`, `data-c303-state`, `data-c304`, `data-shown`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-rack-break`, `data-rack-units`, `data-title`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-c303` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/Captioner.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-c303 = { path = "../../Captioner.WBSps.ca/rust" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
//! Checks a change for one C303, as POST /api/c303 does, and cuts a text into timed caption rows.
use wbs_c303::body::parse;
use wbs_speech::rows::timed;

fn main() {
    let body = serde_json::json!({"id": "stn3", "enable": true, "lang": "fr"});
    let change = parse(body.as_object().unwrap()).expect("a good change");
    assert_eq!(wbs_c303::split(&change.id), Some(("stn", 3))); // ANNOUNCER 3
    // Said from 10 seconds to 14 seconds: each row has at most 32 characters and its own time.
    for (start, end, row) in timed(10.0, 14.0, "Good evening, and welcome to the programme.") {
        println!("{start:.1} to {end:.1} s: {row}");
    }
}
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-c303
cargo run -p wbs-c303 --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-c303` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `Captioner.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/app/captioner-feed.ts`):

  ```ts
  export { captioner, c303Html, c304Html, paint as paintCaptions, press as pressCaptions, api as captionsApiOf } from '../../Captioner.WBSps.ca/web';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

- **In another program:** use `wbs-speech` (phrases, Whisper, caption rows) from ANC.WBSps.ca. It needs no Tap.
- **In the Tap:** `wbs_c303::plug()` adds the 24 captioners and `/api/c303`. The crate needs the Tap's workspace, and the
  INTERCOM (`/api/coms/talk`) to know who talks.
- **As a face:** `c303Html(id, name)` and `c304Html(id, style)` in `web/index.ts` give the HTML. `paint(root)` writes the
  state, and `press(event)` handles a click.
- It is not a plugin for an audio program, and not an insert.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs Captioner.WBSps.ca
```
<!-- /made:test -->

## Install

The engine is part of the Audio Tap, and the face is part of the XTM. There is no separate install for this module.

1. Install the Audio Tap. See [Quick Start](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap#-quick-start).
2. Open https://xtm.wbsps.ca on the same computer.

To install a changed engine, build the Tap with this repository in `modules/Captioner.WBSps.ca`. Then run
`linux/install.sh` in the Tap's folder.

## MIDI 2.0

The draft profile is in [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json). The tool
`tools/midi2_profiles.py` of the WBSps.ca workspace writes these files. Do not edit them by hand.

## Where the words go

| The talker | The words go to |
|---|---|
| A turret with MIC ON | The captions on the air: bright green on the C303. They are ANC in an MXL data flow, and with SEND also ST 2110-40 on the network |
| A turret, a panel or a line that talks to somebody (TALKBACK, a crosspoint) | The ANC screens of the people talked to, and the M5040R of the INTERCOM. Nobody else |

- A caption row on the air is a timed record (DID 50 / SDID 02: who, when, the words) and CEA-608 (DID 61 / SDID 01).
- SEND sends to `239.40.<last number of this machine's address>.11` … `.18`, port 5040, and announces it over SAP. It
  is off until you push it.
- TALKBACK words are never in the captions on the air.
- The words stay in memory for five minutes. None goes to the disk or to the log.
- The voice is not delayed and not changed: the C303 only listens.

## Each one is independent

Each C303 has its own recognizer, model, language, switch and fault. If one stops, the others go on.

- In a split Tap (`host/racks.toml`), each C303 is a process (for example `ward-beck-cc-turret-3`).
- In a Tap that runs as one process, each C303 is a thread.

- A process starts when its talker first talks.
- A C303 lets its model go after two minutes of rest.
- The recognizer is OpenAI's Whisper in Rust, on this machine. No audio leaves it. A model that is not here yet is
  downloaded one time from huggingface.co.
- A larger model hears better, works harder and takes more memory.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
