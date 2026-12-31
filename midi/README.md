# MIDI 2.0 profile: Captioner.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `midi2_profiles.py` of the site building tools; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## c303 (bucket MXL, 17)

Profile `7D 00 00 11 01`. Resources: ResourceList, DeviceInfo, X-State, X-ParameterList, X-Blocks, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

The order is that of every control protocol of the Tap: the inputs, then the named parameters, then bare numbered controls.

### Inputs (source connected, signal state, level)

| Parameter | Kind |
|---|---|
| `inputs/c303/cN-lineN-read-N/source` | text |
| `inputs/c303/cN-lineN-read-N/state` | enum |
| `inputs/c303/cN-lineN-read-N/level_db` | number |
| `inputs/c303/cN-pnlN-read-N/source` | text |
| `inputs/c303/cN-pnlN-read-N/state` | enum |
| `inputs/c303/cN-pnlN-read-N/level_db` | number |
| `inputs/c303/cN-stnN-read-N/source` | text |
| `inputs/c303/cN-stnN-read-N/state` | enum |
| `inputs/c303/cN-stnN-read-N/level_db` | number |

### Parameters

| Parameter | Kind |
|---|---|
| `c303/line1/enable` | bool |
| `c303/line2/enable` | bool |
| `c303/line3/enable` | bool |
| `c303/line4/enable` | bool |
| `c303/line5/enable` | bool |
| `c303/line6/enable` | bool |
| `c303/line7/enable` | bool |
| `c303/line8/enable` | bool |
| `c303/pnl1/enable` | bool |
| `c303/pnl2/enable` | bool |
| `c303/pnl3/enable` | bool |
| `c303/pnl4/enable` | bool |
| `c303/pnl5/enable` | bool |
| `c303/pnl6/enable` | bool |
| `c303/pnl7/enable` | bool |
| `c303/pnl8/enable` | bool |
| `c303/stn1/enable` | bool |
| `c303/stn1/send` | bool |
| `c303/stn2/enable` | bool |
| `c303/stn2/send` | bool |
| `c303/stn3/enable` | bool |
| `c303/stn3/send` | bool |
| `c303/stn4/enable` | bool |
| `c303/stn4/send` | bool |
| `c303/stn5/enable` | bool |
| `c303/stn5/send` | bool |
| `c303/stn6/enable` | bool |
| `c303/stn6/send` | bool |
| `c303/stn7/enable` | bool |
| `c303/stn7/send` | bool |
| `c303/stn8/enable` | bool |
| `c303/stn8/send` | bool |

An input reads `null` when nothing is connected, `connected` when the Tap does not measure it, `silent` or `active` when it does. A level is given only while the state is `active`.
