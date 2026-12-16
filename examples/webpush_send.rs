/*
 * chrono-push
 * webpush_send.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

//! Sends one Web Push message.
//!
//! cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth> [vapid-key.p8 file]
//!
//! Without a key file a new key is made and its public key is printed (the page must subscribe with that key).

mod support;

use chrono_push::webpush::{self, Options, Subscription, VapidKey};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [endpoint, p256dh, auth, rest @ ..] = args.as_slice() else {
        eprintln!("usage: webpush_send <endpoint> <p256dh> <auth> [vapid-pkcs8-file]");
        std::process::exit(2);
    };
    let key = match rest.first() {
        Some(path) => VapidKey::from_pkcs8(&std::fs::read(path).expect("the key file is readable"))
            .expect("the file holds a PKCS#8 key"),
        None => VapidKey::generate().expect("a key can be made"),
    };
    println!("application server key: {}", key.public_key_base64url());
    let subscription =
        Subscription::new(endpoint, p256dh, auth).expect("the subscription is acceptable");
    let request = webpush::build_request(
        &subscription,
        &key,
        "mailto:ops@example.com",
        b"hello",
        &Options::default(),
        support::now_unix(),
    )
    .expect("the request builds");
    let response = support::send(request)
        .await
        .expect("the push service answers");
    println!("{:?}", webpush::classify(&response));
}
