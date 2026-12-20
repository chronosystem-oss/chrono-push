/*
 * chrono-push
 * stress.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Load tests that run offline and only in this process: bodies at the limit, and many requests from many threads.
//!
//! They are `#[ignore]`d. Run them with `scripts/stress.sh`, or
//! `cargo test --release --all-features --test stress -- --ignored stress --nocapture`.
//! Every operation is checked against the value it must give; the line printed at the end of each test
//! has the count, the time and `ok=` against `expected=`.

#![cfg(all(feature = "webpush", feature = "apns", feature = "fcm"))]
#![allow(
    clippy::print_stderr,
    reason = "the result line of a load test is the evidence, and a test binary has no logger"
)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use aws_lc_rs::agreement::{ECDH_P256, PrivateKey};
use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono_push::apns::{
    self, ApnsKey, DeviceToken, Environment, KeyId, Notification, ProviderToken, PushType, TeamId, Topic,
};
use chrono_push::fcm::{self, Message, ProjectId, RegistrationToken, ServiceAccountKey};
use chrono_push::webpush::{self, HEADER_LEN, MAX_PLAINTEXT_LEN, Options, Subscription, VapidKey};
use chrono_push::{Error, ExpiredReason, Response, UnixTime};

const NOW: UnixTime = UnixTime::new(1_800_000_000);
const DEVICE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const THREADS: usize = 8;

fn subscription() -> Subscription {
    let private = PrivateKey::generate(&ECDH_P256).unwrap();
    let public = private.compute_public_key().unwrap();
    Subscription::new(
        "https://fcm.googleapis.com/fcm/send/stress",
        &URL_SAFE_NO_PAD.encode(public.as_ref()),
        "BTBZMqHH6r4Tts7J_aSIgg",
    )
    .unwrap()
}

fn apns_token() -> String {
    let document =
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(document.as_ref())
    );
    let mut provider = ProviderToken::new(
        ApnsKey::from_pem(&pem).unwrap(),
        KeyId::new("ABC123DEFG").unwrap(),
        TeamId::new("TEAM123456").unwrap(),
    );
    provider.get(NOW).unwrap().to_string()
}

fn service_account() -> ServiceAccountKey {
    let pair = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(pair.as_der().unwrap().as_ref())
    );
    let file = serde_json::json!({
        "project_id": "stress-project",
        "private_key": pem,
        "client_email": "push@stress-project.iam.gserviceaccount.com",
        "token_uri": "https://oauth2.googleapis.com/token",
    });
    ServiceAccountKey::from_json(&file.to_string()).unwrap()
}

fn access_token() -> fcm::AccessToken {
    let answer = Response::new(
        200,
        vec![],
        br#"{"access_token":"ya29.stress","expires_in":3599,"token_type":"Bearer"}"#.to_vec(),
    );
    fcm::parse_token_response(&answer, NOW).unwrap()
}

/// Runs `operation` `count` times in total over `threads` threads; it returns whether the result was the expected one.
fn run(name: &str, count: usize, threads: usize, operation: &(dyn Fn(usize) -> bool + Sync)) {
    let correct = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= count {
                        break;
                    }
                    if operation(index) {
                        correct.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let elapsed = started.elapsed();
    let ok = correct.load(Ordering::Relaxed);
    #[allow(
        clippy::cast_precision_loss,
        reason = "a rough per-operation figure for the log"
    )]
    let per_op_us = elapsed.as_secs_f64() * 1e6 / count as f64;
    let verdict = if ok == count { "PASS" } else { "FAIL" };
    eprintln!(
        "STRESS {verdict} {name}: expected={count} ok={ok} threads={threads} total_ms={} per_op_us={per_op_us:.1}",
        elapsed.as_millis()
    );
    assert_eq!(ok, count, "{name}");
}

fn device() -> DeviceToken {
    DeviceToken::new(DEVICE).unwrap()
}

fn project() -> ProjectId {
    ProjectId::new("stress-project").unwrap()
}

fn registration() -> RegistrationToken {
    RegistrationToken::new("registration-token").unwrap()
}

fn topic_of(text: &str) -> Topic {
    Topic::new(text).unwrap()
}

fn data_of_size(size: usize) -> Message {
    // key "k" is 1 byte, so the value is size - 1
    Message::data(BTreeMap::from([("k".to_string(), "v".repeat(size - 1))]))
}

fn apns_notification(push_type: PushType, topic: &str, size: usize) -> Notification {
    Notification {
        push_type,
        ..Notification::new(topic_of(topic), vec![b'{'; size])
    }
}

#[test]
#[ignore = "load test"]
fn stress_limit_webpush_3993_and_3994() {
    let key = VapidKey::generate().unwrap();
    let subscription = subscription();
    let build = |len: usize| {
        webpush::build_request(
            &subscription,
            &key,
            "mailto:ops@example.com",
            &vec![b'a'; len],
            &Options::default(),
            NOW,
        )
    };
    run("webpush at the limit (3993 bytes, body 4096)", 10_000, 1, &|_| {
        build(MAX_PLAINTEXT_LEN)
            .is_ok_and(|request| request.body.len() == HEADER_LEN + MAX_PLAINTEXT_LEN + 17)
    });
    run("webpush one byte over (3994 bytes)", 10_000, 1, &|_| {
        matches!(
            build(MAX_PLAINTEXT_LEN + 1),
            Err(Error::PayloadTooLarge {
                max: 3993,
                actual: 3994
            })
        )
    });
}

#[test]
#[ignore = "load test"]
fn stress_limit_apns_alert_4096_and_4097() {
    let build = |size: usize| {
        apns::build_request(
            &device(),
            Environment::Sandbox,
            "a.b.c",
            &apns_notification(PushType::Alert, "app.ios", size),
        )
    };
    run("apns alert at the limit (4096)", 10_000, 1, &|_| {
        build(4_096).is_ok_and(|request| request.body.len() == 4_096)
    });
    run("apns alert one byte over (4097)", 10_000, 1, &|_| {
        matches!(
            build(4_097),
            Err(Error::PayloadTooLarge {
                max: 4_096,
                actual: 4_097
            })
        )
    });
}

#[test]
#[ignore = "load test"]
fn stress_limit_apns_voip_5120_and_5121() {
    let build = |size: usize| {
        apns::build_request(
            &device(),
            Environment::Sandbox,
            "a.b.c",
            &apns_notification(PushType::Voip, "app.ios.voip", size),
        )
    };
    run("apns voip at the limit (5120)", 10_000, 1, &|_| {
        build(5_120).is_ok_and(|request| request.body.len() == 5_120)
    });
    run("apns voip one byte over (5121)", 10_000, 1, &|_| {
        matches!(
            build(5_121),
            Err(Error::PayloadTooLarge {
                max: 5_120,
                actual: 5_121
            })
        )
    });
    run("apns voip with a bare bundle id as topic", 10_000, 1, &|_| {
        matches!(
            apns::build_request(
                &device(),
                Environment::Sandbox,
                "a.b.c",
                &apns_notification(PushType::Voip, "app.ios", 100)
            ),
            Err(Error::InvalidInput(_))
        )
    });
}

#[test]
#[ignore = "load test"]
fn stress_limit_fcm_4096_and_4097() {
    let token = access_token();
    let build = |size: usize| fcm::build_request(&project(), &token, &registration(), &data_of_size(size));
    run("fcm at the limit (4096)", 10_000, 1, &|_| {
        build(4_096).is_ok_and(|request| request.body.len() > 4_096)
    });
    run("fcm one byte over (4097)", 10_000, 1, &|_| {
        matches!(
            build(4_097),
            Err(Error::PayloadTooLarge {
                max: 4_096,
                actual: 4_097
            })
        )
    });
}

#[test]
#[ignore = "load test"]
fn stress_webpush_100k_requests_8_threads() {
    let key = VapidKey::generate().unwrap();
    let subscription = subscription();
    run("webpush 100000 requests", 100_000, THREADS, &|index| {
        let message = format!("{{\"n\":{index}}}");
        webpush::build_request(
            &subscription,
            &key,
            "mailto:ops@example.com",
            message.as_bytes(),
            &Options::default(),
            NOW,
        )
        .is_ok_and(|request| {
            request.url == "https://fcm.googleapis.com/fcm/send/stress"
                && request.body.len() == HEADER_LEN + message.len() + 17
                && request
                    .header("authorization")
                    .is_some_and(|value| value.starts_with("vapid t="))
        })
    });
}

#[test]
#[ignore = "load test"]
fn stress_apns_100k_requests_8_threads() {
    let jwt = apns_token();
    run(
        "apns 100000 requests (alert and voip)",
        100_000,
        THREADS,
        &|index| {
            let (push_type, topic) = if index % 2 == 0 {
                (PushType::Alert, "app.ios")
            } else {
                (PushType::Voip, "app.ios.voip")
            };
            let body = format!("{{\"n\":{index}}}").into_bytes();
            let notification = Notification {
                push_type,
                ..Notification::new(topic_of(topic), body.clone())
            };
            apns::build_request(&device(), Environment::Production, &jwt, &notification).is_ok_and(
                |request| {
                    request.body == body
                        && request.header("apns-topic") == Some(topic)
                        && request.header("authorization") == Some(format!("bearer {jwt}").as_str())
                },
            )
        },
    );
}

#[test]
#[ignore = "load test"]
fn stress_fcm_100k_requests_8_threads() {
    let token = access_token();
    run("fcm 100000 requests", 100_000, THREADS, &|index| {
        let message = Message::call([("n".to_string(), index.to_string())]);
        fcm::build_request(&project(), &token, &registration(), &message).is_ok_and(|request| {
            request.url == "https://fcm.googleapis.com/v1/projects/stress-project/messages:send"
                && request.header("authorization") == Some("Bearer ya29.stress")
                && serde_json::from_slice::<serde_json::Value>(&request.body).is_ok_and(|json| {
                    json["message"]["data"]["n"]
                        .as_str()
                        .and_then(|n| n.parse::<usize>().ok())
                        == Some(index)
                })
        })
    });
}

#[test]
#[ignore = "load test"]
fn stress_fcm_2000_rs256_assertions_8_threads() {
    let key = service_account();
    run("fcm 2000 RS256 token requests", 2_000, THREADS, &|index| {
        let now = NOW + i64::try_from(index).unwrap_or(0);
        fcm::build_token_request(&key, now).is_ok_and(|request| {
            request.url == fcm::TOKEN_URI && request.body.starts_with(b"grant_type=urn%3Aietf")
        })
    });
}

#[test]
#[ignore = "load test"]
fn stress_answers_100k_classified_8_threads() {
    use chrono_push::Outcome;
    let gone = Response::new(
        404,
        vec![],
        br#"{"error":{"status":"NOT_FOUND","details":[{"@type":"type.googleapis.com/google.firebase.fcm.v1.FcmError","errorCode":"UNREGISTERED"}]}}"#.to_vec(),
    );
    let reason = Response::new(410, vec![], br#"{"reason":"Unregistered"}"#.to_vec());
    run(
        "classify 100000 answers",
        100_000,
        THREADS,
        &|index| match index % 3 {
            0 => fcm::classify(&gone) == Outcome::Expired(ExpiredReason::Unregistered),
            1 => apns::classify(&reason) == Outcome::Expired(ExpiredReason::Unregistered),
            _ => {
                webpush::classify(&Response::new(410, vec![], vec![]))
                    == Outcome::Expired(ExpiredReason::Gone)
            }
        },
    );
}
