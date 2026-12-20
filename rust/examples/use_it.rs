// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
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
