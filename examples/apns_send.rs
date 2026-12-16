/*
 * chrono-push
 * apns_send.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

//! Sends one APNs notification.
//!
//! cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token> [sandbox]

mod support;

use chrono_push::apns::{self, ApnsKey, Environment, Notification, Payload, ProviderToken};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [p8, key_id, team_id, topic, device_token, rest @ ..] = args.as_slice() else {
        eprintln!(
            "usage: apns_send <AuthKey.p8> <key id> <team id> <topic> <device token> [sandbox]"
        );
        std::process::exit(2);
    };
    let environment = if rest.first().is_some_and(|word| word == "sandbox") {
        Environment::Sandbox
    } else {
        Environment::Production
    };
    let key = ApnsKey::from_pem(&std::fs::read_to_string(p8).expect("the .p8 file is readable"))
        .expect("the file holds a .p8 key");
    let mut provider = ProviderToken::new(key, key_id, team_id).expect("the ids are acceptable");
    let payload = Payload::new()
        .alert_text("chrono-push", "hello")
        .to_vec()
        .expect("the payload builds");
    let notification = Notification::new(topic, payload);
    let jwt = provider
        .get(support::now_unix())
        .expect("the token can be signed")
        .to_string();
    let request = apns::build_request(device_token, environment, &jwt, &notification)
        .expect("the request builds");
    let response = support::send(request).await.expect("APNs answers");
    println!("{:?}", apns::classify(&response));
}
