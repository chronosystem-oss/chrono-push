/*
 * chrono-push
 * webpush_send.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sends one Web Push message.
//!
//! `cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth> [vapid-key.p8 file]`
//!
//! Without a key file a new key is made and its public key is printed (the page must subscribe with that key).

#![allow(clippy::print_stdout, reason = "an example prints its result")]

mod support;

use chrono_push::webpush::{self, Options, Subscription, VapidKey};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [endpoint, p256dh, auth, rest @ ..] = args.as_slice() else {
        eprintln!("usage: webpush_send <endpoint> <p256dh> <auth> [vapid-pkcs8-file]");
        std::process::exit(2);
    };
    let key = match rest.first() {
        Some(path) => VapidKey::from_pkcs8(&std::fs::read(path)?)?,
        None => VapidKey::generate()?,
    };
    println!("application server key: {}", key.public_key_base64url());
    let subscription = Subscription::new(endpoint, p256dh, auth)?;
    let request = webpush::build_request(
        &subscription,
        &key,
        "mailto:ops@example.com",
        b"hello",
        &Options::default(),
        support::now_unix()?,
    )?;
    let response = support::send(request).await?;
    println!("{}", support::summary(&response));
    println!("{:?}", webpush::classify(&response));
    Ok(())
}
