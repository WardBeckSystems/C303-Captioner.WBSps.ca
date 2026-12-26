# Test: C303 Captioning Module

## Automated test

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca)):

```sh
node tools/module-test.mjs Captioner.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| `cargo test -p wbs-c303` | A change of one C303 leaves the others. Only a talker that somebody hears is written down. A worker's report comes to its own C303. The end of the talk ends the phrase. Each turret has a group of its own, and a panel has none. The API schemas are current |
| The XTM, headless, on INTERCOM | 24 C303s, 16 C304s. With `--golden`, the eight C303s of the tab CC PANELS as stored in `test/golden/coms-cc-panels.json` |
| `GET /api/c303` (only when the Tap answers) | The keys `units`, `models`, `langs`, `refused` |

`cargo test -p wbs-coms` (in the Audio Tap) checks who is on the air.

## Test by hand

1. Give ANNOUNCER 1 and ANNOUNCER 2 a microphone each. Push MIC ON on both, and speak into both.
2. Make sure that each C303 shows its own words in green, and that each C304 shows the last ones.
3. Push CAPTION on the C304 of ANNOUNCER 1. Make sure that only C303 number 1 goes to OFF.
4. Push MIC OFF. Set a crosspoint from ANNOUNCER 2 to PANEL 1, and hold TALKBACK while you speak. Make sure that the
   words are dim with a bar at the left, and that they show on PANEL 1 and on no other panel.
5. In a split Tap, end the process `ward-beck-cc-turret-1`. Make sure that ANNOUNCER 2 goes on.

Last test by hand: no record.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```
