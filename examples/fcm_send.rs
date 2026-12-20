/*
 * chrono-push
 * fcm_send.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sends one FCM message with a service account key: fetches an access token, then sends.
//!
//! `cargo run --example fcm_send --features reqwest,fcm -- <service-account.json> <registration token> [call]`
//!
//! With `call` it sends [`Message::call`]: data only, priority `HIGH`, for an incoming call.

#![allow(clippy::print_stdout, reason = "an example prints its result")]

mod support;

use chrono_push::fcm::{self, Message, ServiceAccountKey, TokenCache};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (key_file, registration_token, call) = match args.as_slice() {
        [key_file, registration_token] => (key_file, registration_token, false),
        [key_file, registration_token, word] if word == "call" => (key_file, registration_token, true),
        _ => {
            eprintln!("usage: fcm_send <service-account.json> <registration token> [call]");
            std::process::exit(2);
        }
    };
    let key = ServiceAccountKey::from_json(&std::fs::read_to_string(key_file)?)?;
    let now = support::now()?;

    // Keep one cache per key; the token is good for about an hour.
    let mut cache = TokenCache::new();
    if cache.fresh(now).is_none() {
        let answer = support::send(fcm::build_token_request(&key, now)?).await?;
        cache.store(fcm::parse_token_response(&answer, now)?);
    }
    let token = cache.fresh(now).ok_or("the access token is already expired")?;

    let message = if call {
        Message::call([("caller".to_string(), "chrono-push".to_string())])
    } else {
        Message::notification("chrono-push", "hello")
    };
    let request = fcm::build_request(key.project_id(), token, &registration_token.parse()?, &message)?;
    let response = support::send(request).await?;
    println!("{}", support::summary(&response));
    println!("{:?}", fcm::classify(&response));
    Ok(())
}
