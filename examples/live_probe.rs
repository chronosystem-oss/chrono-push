/*
 * chrono-push
 * live_probe.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sends a few requests with throwaway keys to the real services and prints the answer and its `Outcome`.
//!
//! Every key, id and token is made here and is not known to any service, so each service must refuse the
//! request: this checks that the requests are well formed enough to be read and that the answers are
//! classified as documented. Nothing is delivered. Run it by hand, never in a loop:
//!
//! `cargo run --example live_probe --features reqwest,webpush,apns,fcm`

#![allow(clippy::print_stdout, reason = "an example prints its result")]

mod support;

use std::fmt::Write as _;

use aws_lc_rs::agreement::{ECDH_P256, PrivateKey};
use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono_push::apns::{
    self, ApnsKey, DeviceToken, Environment, Notification, Payload, ProviderToken, PushType,
};
use chrono_push::fcm::{self, Message, ServiceAccountKey};
use chrono_push::webpush::{self, Options, Subscription, VapidKey};
use chrono_push::{Request, Response, UnixTime};

type Failure = Box<dyn std::error::Error>;

fn random_hex(bytes: usize) -> Result<String, Failure> {
    let mut buffer = vec![0_u8; bytes];
    aws_lc_rs::rand::fill(&mut buffer)?;
    let mut text = String::with_capacity(bytes * 2);
    for byte in buffer {
        write!(text, "{byte:02x}")?;
    }
    Ok(text)
}

fn pem(der: &[u8]) -> String {
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der)
    )
}

/// The answer in one line: only letters, digits and a few signs of the first 200 bytes of the body.
fn body_text(response: &Response) -> String {
    String::from_utf8_lossy(&response.body)
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(200)
        .collect()
}

async fn probe(
    label: &str,
    request: Request,
    classify: impl Fn(&Response) -> String,
) -> Result<Response, Failure> {
    let origin = request.url.split('/').take(3).collect::<Vec<_>>().join("/");
    let response = support::send(request).await?;
    println!(
        "PROBE {label} | endpoint={origin} | status={} | body={} | outcome={}",
        response.status,
        body_text(&response),
        classify(&response)
    );
    Ok(response)
}

async fn apns_probe(now: UnixTime) -> Result<(), Failure> {
    let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())?;
    let mut provider = ProviderToken::new(
        ApnsKey::from_pem(&pem(document.as_ref()))?,
        "ZZ9ZZ9ZZ9".parse()?,
        "ZZ9ZZ9ZZ9".parse()?,
    );
    let jwt = provider.get(now)?.to_string();
    let device: DeviceToken = random_hex(32)?.parse()?;
    let payload = Payload::new().alert_text("probe", "probe").to_vec()?;
    let alert = Notification::new("com.example.chronopushprobe".parse()?, payload);
    let voip = Notification {
        push_type: PushType::Voip,
        ..Notification::new(
            "com.example.chronopushprobe.voip".parse()?,
            br#"{"call":"probe"}"#.to_vec(),
        )
    };
    for (label, notification) in [("apns sandbox alert", alert), ("apns sandbox voip", voip)] {
        let request = apns::build_request(&device, Environment::Sandbox, &jwt, &notification)?;
        probe(label, request, |response| {
            format!("{:?}", apns::classify(response))
        })
        .await?;
    }
    Ok(())
}

async fn google_probe(now: UnixTime) -> Result<(), Failure> {
    let pair = RsaKeyPair::generate(KeySize::Rsa2048)?;
    let file = serde_json::json!({
        "project_id": "chrono-push-probe-none",
        "private_key": pem(pair.as_der()?.as_ref()),
        "client_email": "probe@chrono-push-probe-none.iam.gserviceaccount.com",
        "token_uri": fcm::TOKEN_URI,
    });
    let key = ServiceAccountKey::from_json(&file.to_string())?;
    let response = probe(
        "google token endpoint",
        fcm::build_token_request(&key, now)?,
        |response| match fcm::parse_token_response(response, now) {
            Ok(_) => "AccessToken (unexpected)".to_string(),
            Err(error) => format!("Err({error})"),
        },
    )
    .await?;
    // The same refusal shaped like an answer of the token endpoint must not become a token.
    assert!(fcm::parse_token_response(&response, now).is_err());

    let answer = Response::new(
        200,
        vec![],
        br#"{"access_token":"probe-bearer-not-a-real-token","expires_in":3599,"token_type":"Bearer"}"#
            .to_vec(),
    );
    let fake = fcm::parse_token_response(&answer, now)?;
    let message = Message::call([("type".to_string(), "probe".to_string())]);
    let request = fcm::build_request(
        key.project_id(),
        &fake,
        &format!("probe:{}", random_hex(16)?).parse()?,
        &message,
    )?;
    probe("fcm messages:send with a fake bearer", request, |response| {
        format!("{:?}", fcm::classify(response))
    })
    .await?;
    Ok(())
}

async fn webpush_probe(now: UnixTime) -> Result<(), Failure> {
    let vapid = VapidKey::generate()?;
    for (label, base) in [
        (
            "webpush fcm.googleapis.com",
            "https://fcm.googleapis.com/fcm/send/",
        ),
        (
            "webpush mozilla autopush",
            "https://updates.push.services.mozilla.com/wpush/v2/",
        ),
    ] {
        let private = PrivateKey::generate(&ECDH_P256)?;
        let public = private.compute_public_key()?;
        let mut auth = [0_u8; 16];
        aws_lc_rs::rand::fill(&mut auth)?;
        let subscription = Subscription::new(
            &format!("{base}{}", random_hex(32)?),
            &URL_SAFE_NO_PAD.encode(public.as_ref()),
            &URL_SAFE_NO_PAD.encode(auth),
        )?;
        let request = webpush::build_request(
            &subscription,
            &vapid,
            "mailto:probe@example.com",
            b"probe",
            &Options::default(),
            now,
        )?;
        probe(label, request, |response| {
            format!("{:?}", webpush::classify(response))
        })
        .await?;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Failure> {
    let now = support::now()?;
    apns_probe(now).await?;
    google_probe(now).await?;
    webpush_probe(now).await?;
    Ok(())
}
