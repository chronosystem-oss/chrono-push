# chrono-push

English | [日本語](README.ja.md)

A Rust library that builds the requests for Web Push and APNs and tells you what the answers mean. It does no I/O: you send the request with your own HTTP client, behind your own egress rules.

Status: early development (version 0.1). The API may still change before 1.0. chrono-push is not on crates.io; depend on it by git and pin a commit (the toolchain is pinned in `rust-toolchain.toml`).

## What it does

| Does | Does not |
|---|---|
| Web Push: VAPID key (generate, PKCS#8 in and out), ES256 token (RFC 8292), `aes128gcm` encryption (RFC 8291), `TTL`, `Urgency` and `Topic` headers | Open a connection, depend on an HTTP client or an async runtime |
| APNs: `.p8` key, provider token rebuilt every 20 minutes, `apns-*` headers, production and sandbox hosts | Keep subscriptions, device tokens, queues or retries: that is the product's database and business |
| Endpoint policy: https, port 443, no user information, no IP address, only FCM, Mozilla, Apple and Windows push hosts | Resolve DNS (pin the address in your egress layer) |
| Answer classification: delivered, expired, retry (with `Retry-After`), key rejected, rejected | Send to FCM (Android); add the `fcm` feature when a second user needs it |
| Body size limits (4096 bytes for both), `zeroize` for secrets, `Debug` that hides keys, tokens and endpoint paths | Store secrets: the product's secret store holds the VAPID key and the `.p8` file |

Crypto is [aws-lc-rs](https://crates.io/crates/aws-lc-rs) (ES256, ECDH P-256, HKDF, AES-128-GCM). Time is always an argument (`now_unix`), so tests need no clock.

Cargo features: `webpush` and `apns` (both on by default). `reqwest` is only for the two examples.

## Usage

Web Push:

```rust
use chrono_push::webpush::{self, Options, Subscription, VapidKey};
use chrono_push::Outcome;

// Once: make a key and keep `key.to_pkcs8()` in your secret store. The browser subscribes with `key.public_key_base64url()`.
let key = VapidKey::generate()?;

// When a browser subscribes: the endpoint is checked against the policy right here.
let subscription = Subscription::new(endpoint, p256dh, auth)?;

// To send: you get a request; send it as is.
let request = webpush::build_request(&subscription, &key, "mailto:ops@example.com", message, &Options::default(), now_unix)?;
let response = my_http_client_send(request).await;          // your egress, your timeouts
match webpush::classify(&response) {
    Outcome::Delivered => {}
    Outcome::Expired(_) => { /* delete the subscription */ }
    Outcome::Retry { after } => { /* queue again, no sooner than `after` */ }
    Outcome::KeyRejected => { /* the VAPID key is wrong: alert an operator */ }
    Outcome::Rejected { status, .. } => { /* do not retry this request */ }
}
```

APNs:

```rust
use chrono_push::apns::{self, ApnsKey, Environment, Notification, Payload, ProviderToken};

let key = ApnsKey::from_pem(&std::fs::read_to_string("AuthKey_ABC123DEFG.p8")?)?;
let mut provider = ProviderToken::new(key, "ABC123DEFG", "TEAM123456")?;   // keep one, behind your lock

let payload = Payload::new().alert_loc_keys("done.title", "done.body").badge(1).to_vec()?;
let notification = Notification::new("com.example.app", payload);
let jwt = provider.get(now_unix)?.to_string();                          // the same for 20 minutes
let request = apns::build_request(device_token, Environment::Production, &jwt, &notification)?;
let response = my_http2_client_send(request).await;                       // APNs needs HTTP/2
let outcome = apns::classify(&response);
```

A connection that never got an answer is `Outcome::transport_failure()`, which is a retry.

To try it against a real service: `cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth>` and `cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token>`.

## Answer table

| Service | Status | Outcome |
|---|---|---|
| Web Push | 2xx | `Delivered` |
| Web Push | 404, 410 | `Expired("gone")` |
| Web Push | 429, 5xx | `Retry` (reads `Retry-After` in seconds) |
| Web Push | 401, 403 | `KeyRejected` |
| Web Push | other | `Rejected` |
| APNs | 2xx | `Delivered` |
| APNs | 410, or reason `Unregistered` | `Expired("unregistered")` |
| APNs | 400 with `BadDeviceToken` | `Expired("bad_device_token")` |
| APNs | 403 | `KeyRejected` |
| APNs | 429, 5xx | `Retry` |
| APNs | other | `Rejected` with the reason |

## Endpoint policy

| Allowed | Refused |
|---|---|
| `fcm.googleapis.com`, `updates.push.services.mozilla.com`, `*.push.apple.com`, `*.notify.windows.com` over https on port 443 | http, other ports, `user:pass@`, IP addresses (also `2130706433`, `[::1]`), a trailing dot, look-alikes such as `evilfcm.googleapis.com.example`, endpoints over 2048 bytes |

## Development

The gate runs locally; GitHub Actions are not used. Install it once with `lefthook install`: pre-commit checks signature headers, `cargo fmt` and clippy, and pre-push runs `scripts/check.sh` (signature headers, fmt, clippy with every feature set, test, doc, deny). See [CONTRIBUTING.md](CONTRIBUTING.md).

```sh
scripts/check.sh
```

The Web Push encryption is checked against the values of RFC 8291 appendix A.

## License

MIT OR Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
