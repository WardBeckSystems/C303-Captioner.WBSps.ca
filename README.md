# C303 Captioning Module

Each announcer of the INTERCOM goes through a closed captioner of their own. The C303 listens to the voice at the end
of the turret's bucket (M7886, M755, M467 gate, M462B EQ, M466 compressor) and writes down what is said. The C304 is
its remote, on the terminal itself.

There are 24 C303s: one for each M7886 turret, each M7880 panel and each line.

| Module | Where | What it does |
|---|---|---|
| **C303** | The last module of each turret's bucket. A bucket each for the panels and the lines | The words, the state, MODEL, LANGUAGE, CAPTION (on or off), SEND (turrets), CLEAR |
| **C304** | A strip on the M7886 turret and the M7880 panel, also in their own windows | CAPTION of its C303, a lamp and the last words |

## How to use

In the XTM, open INTERCOM. The C303 of a turret is the last module of its bucket. The C303s of the panels are in CC
PANELS, and those of the lines in CC LINES. CAPTION is on from the start, so talk and read.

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

Each C303 is a process of the Ward-Beck Audio Tap (`ward-beck-cc-turret-3`), with its own recognizer, model, language,
switch and fault. If one stops, the others go on.

- A process starts when its talker first talks. It lets its model go after two minutes of rest.
- The recognizer is OpenAI's Whisper in Rust, on this machine. No audio leaves it. A model that is not here yet is
  downloaded one time from huggingface.co.
- A larger model hears better, works harder and takes more memory.

## API

```
GET  /api/c303    {units: [{id, enable, send, size, lang, state, talking, air, lag_s, dropped, error, rows, …}], models, langs, refused}
POST /api/c303    {"id": "stn3", "enable": true} | {"id": "stn3", "send": true} | {"id": "pnl1", "size": "small"}
                  | {"id": "line2", "lang": "fr"} | {"id": "all", "enable": false} | {"id": "stn3", "clear": true}
```

- `id`: `stn1` … `stn8` (turrets), `pnl1` … `pnl8` (panels), `line1` … `line8`.
- The settings are in `c303.json` beside the Tap's log.
- Each CAPTION and SEND is a parameter of the Tap (`c303/stn3/enable`), so IS-12, LOGIC and the API card have it.

The speech library (`wbs-speech`) and the ANC wire format are in
[ANC.WBSps.ca](https://github.com/WardBeckSystems/ANC.WBSps.ca), which the M5040C uses too.

## Reuse it

- **In another program:** use `wbs-speech` (phrases, Whisper, caption rows) from ANC.WBSps.ca. It needs no Tap.
- **In the Tap:** `wbs_c303::plug()` adds the 24 captioners and `/api/c303`. The crate needs the Tap's workspace, and the
  INTERCOM (`/api/coms/talk`) to know who talks.
- **As a face:** `c303Html(id, name)` and `c304Html(id, style)` in `web/index.ts` give the HTML. `paint(root)` writes the
  state, and `press(event)` handles a click.
- It is not a plugin for an audio program, and not an insert.
