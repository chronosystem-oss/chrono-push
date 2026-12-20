/*
 * chrono-push
 * apns_send.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sends one APNs notification.
//!
//! `cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token> [sandbox] [voip]`
//!
//! With `voip` the topic must end in `.voip` and the body is a `PushKit` payload with no alert.

#![allow(clippy::print_stdout, reason = "an example prints its result")]

mod support;

use chrono_push::apns::{self, ApnsKey, Environment, Notification, Payload, ProviderToken, PushType};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [p8, key_id, team_id, topic, device_token, rest @ ..] = args.as_slice() else {
        eprintln!("usage: apns_send <AuthKey.p8> <key id> <team id> <topic> <device token> [sandbox] [voip]");
        std::process::exit(2);
    };
    if let Some(word) = rest
        .iter()
        .find(|word| !matches!(word.as_str(), "sandbox" | "voip"))
    {
        eprintln!("unknown word {word:?}: only sandbox and voip are allowed");
        std::process::exit(2);
    }
    let environment = if rest.iter().any(|word| word == "sandbox") {
        Environment::Sandbox
    } else {
        Environment::Production
    };
    let key = ApnsKey::from_pem(&std::fs::read_to_string(p8)?)?;
    let mut provider = ProviderToken::new(key, key_id.parse()?, team_id.parse()?);
    let voip = rest.iter().any(|word| word == "voip");
    let payload = if voip {
        Payload::new()
            .custom("call", serde_json::json!({ "from": "chrono-push" }))
            .to_vec()?
    } else {
        Payload::new().alert_text("chrono-push", "hello").to_vec()?
    };
    let mut notification = Notification::new(topic.parse()?, payload);
    if voip {
        notification.push_type = PushType::Voip;
    }
    let jwt = provider.get(support::now()?)?.to_string();
    let request = apns::build_request(&device_token.parse()?, environment, &jwt, &notification)?;
    let response = support::send(request).await?;
    println!("{}", support::summary(&response));
    println!("{:?}", apns::classify(&response));
    Ok(())
}
