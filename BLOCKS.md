# Block diagrams: Captioner.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## C303 Captioning Module

Read from: [rust/src/worker.rs](rust/src/worker.rs), [rust/src/watch.rs](rust/src/watch.rs), [rust/src/api.rs](rust/src/api.rs), [rust/src/send.rs](rust/src/send.rs), [rust/src/plugin.rs](rust/src/plugin.rs), [rust/Cargo.toml (wbs-speech and wbs-anc-wire of M5040-ANC)](rust/Cargo.toml (wbs-speech and wbs-anc-wire of M5040-ANC)), [module.json](module.json)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| TALK WATCH | control | reads /api/coms/talk every 150 ms: which flow the talker has, whom they talk to and whether the microphone is on air | – |
| CAPTION ON | switch | one captioner for each of 8 turrets, 8 panels and 8 lines; off lets the model and the waiting phrases go | `c303/stn1/enable` `c303/stn2/enable` `c303/stn3/enable` `c303/stn4/enable` `c303/stn5/enable` `c303/stn6/enable` `c303/stn7/enable` `c303/stn8/enable` `c303/pnl1/enable` `c303/pnl2/enable` `c303/pnl3/enable` `c303/pnl4/enable` `c303/pnl5/enable` `c303/pnl6/enable` `c303/pnl7/enable` `c303/pnl8/enable` `c303/line1/enable` `c303/line2/enable` `c303/line3/enable` `c303/line4/enable` `c303/line5/enable` `c303/line6/enable` `c303/line7/enable` `c303/line8/enable` |
| TALKER FLOW | input | the flow of the talker, 1 to the allowed channel count; starts up to 2 s back, plus 0.25 s before the talk began | – |
| MONO SUM | mixer | the average of the channels | – |
| RESAMPLE 16K | filter | windowed-sinc resampler to 16 kHz, cut at 0.9 of the narrower band | – |
| PHRASE CUT | detector | 30 ms frames; speech is over -50 dBFS and 9 dB over the noise floor; ends after 0.4 s quiet, 0.3 s padding, cut at 5 s, at least 0.25 s of speech | – |
| PHRASE QUEUE | store | 16 phrases (more are dropped and counted); waiting phrases of the same talk are joined up to 18 s | – |
| LOG MEL | processor | 80 band mel spectrogram, at least 10 s of window | – |
| WHISPER ENCODER | processor | Whisper tiny, base (default) or small, on the processor, at most 2 threads | – |
| WHISPER DECODER | processor | greedy: the most probable token at each step, up to 8 a second plus 24 | – |
| CONFIDENCE GATE | dynamics | nothing is written under a mean log probability of -1.0, or under -0.4 when no-speech is over 0.6; a run said 3 times or more is kept once | – |
| TIMED ROWS | processor | rows of at most 32 characters, timed by their share of the letters | – |
| CAPTION ROWS | store | the last 12 rows, at most 300 s old, in /api/c303 | – |
| TO PANELS | output | the text, sent to the talked-to people through /api/anc | – |
| CAPTION QUEUE | store | turrets on air only: CEA-608 (Consumer Electronics Association caption standard) pairs and a text record sent 5 times | – |
| ANC PACKETS | processor | one tick each 40 ms: a caption distribution packet on line 10, up to 3 text records on line 12 every third tick | – |
| MXL DATA FLOW | output | written when the MXL SDK (software development kit) is loaded | – |
| ST 2110-40 SEND | switch | SEND sends the packets as RTP (Real-time Transport Protocol) to 239.40.host.10+turret | `c303/stn1/send` `c303/stn2/send` `c303/stn3/send` `c303/stn4/send` `c303/stn5/send` `c303/stn6/send` `c303/stn7/send` `c303/stn8/send` |
| ANC MULTICAST | output | SMPTE 291 ancillary data over UDP, announced by SAP (Session Announcement Protocol) | – |
