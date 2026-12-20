# chrono-push

English | [日本語](README.ja.md)

A Rust library that builds the requests for Web Push, APNs and FCM (Android) and tells you what the answers mean. It does no I/O: you send the request with your own HTTP client, behind your own egress rules.

Status: early development (version 0.1). The API may still change before 1.0. chrono-push is not on crates.io; depend on it by git and pin a commit (the toolchain is pinned in `rust-toolchain.toml`).

## What it does

| Does | Does not |
|---|---|
| Web Push: VAPID key (generate, PKCS#8 in and out), ES256 token (RFC 8292), `aes128gcm` encryption (RFC 8291), `TTL`, `Urgency` and `Topic` headers | Open a connection, depend on an HTTP client or an async runtime |
| APNs: `.p8` key, provider token rebuilt every 20 minutes, `apns-*` headers, the topic suffix of each push type (`<bundle>.voip` for `VoIP`), production and sandbox hosts | Keep subscriptions, device tokens, queues or retries: that is the product's database and business |
| Endpoint policy: https, port 443, no user information, no IP address, only FCM, Mozilla, Apple and Windows push hosts | Resolve DNS (pin the address in your egress layer) |
| FCM (Android, feature `fcm`): Google service account key, OAuth 2.0 access token (RS256 JWT assertion, `TokenCache`), HTTP v1 `messages:send` with data, notification, `android.priority`, `ttl`, `collapse_key` and the notification channel (`android.notification.channel_id`) | Fetch the access token for you: the product sends the token request with its own client |
| Answer classification: delivered, expired, retry (with `Retry-After`), key rejected, rejected | Act on an answer: the product deletes, retries or alerts |
| Body size limits (4096 bytes; 5120 for `VoIP`; 4096 for FCM data and notification), `zeroize` for secrets, `Debug` that hides keys, tokens and endpoint paths | Store secrets: the product's secret store holds the VAPID key, the `.p8` file and the service account key |

Crypto is [aws-lc-rs](https://crates.io/crates/aws-lc-rs) (ES256, RS256, ECDH P-256, HKDF, AES-128-GCM). Time is always an argument (`now` below is a `chrono_push::UnixTime`), so tests need no clock.

Cargo features: `webpush` and `apns` (both on by default) and `fcm` (off by default: `features = ["fcm"]`). `reqwest` is only for the examples.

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
let request = webpush::build_request(&subscription, &key, "mailto:ops@example.com", message, &Options::default(), now)?;
let response = my_http_client_send(request).await;          // your egress, your timeouts
match webpush::classify(&response) {
    Outcome::Delivered => {}
    Outcome::Expired(_) => { /* delete the subscription */ }
    Outcome::Retry { after } => { /* queue again, no sooner than `after` */ }
    Outcome::KeyRejected { .. } => { /* the VAPID key is wrong: alert an operator */ }
    Outcome::Rejected { status, .. } => { /* do not retry this request */ }
}
```

APNs:

```rust
use chrono_push::apns::{self, ApnsKey, DeviceToken, Environment, Notification, Payload, ProviderToken, Topic};

let key = ApnsKey::from_pem(&std::fs::read_to_string("AuthKey_ABC123DEFG.p8")?)?;
let mut provider = ProviderToken::new(key, "ABC123DEFG".parse()?, "TEAM123456".parse()?);   // keep one, behind your lock

let payload = Payload::new().alert_loc_keys("done.title", "done.body").badge(1).to_vec()?;
let notification = Notification::new(Topic::new("com.example.app")?, payload);
let jwt = provider.get(now)?.to_string();                          // the same for 20 minutes
let request = apns::build_request(&DeviceToken::new(device_token)?, Environment::Production, &jwt, &notification)?;
let response = my_http2_client_send(request).await;                       // APNs needs HTTP/2
let outcome = apns::classify(&response);
```

APNs `VoIP` (an incoming call): the topic is the bundle id with `.voip`, and `build_request` refuses a bare bundle id.

```rust
use chrono_push::apns::{Notification, PushType, Topic};

let mut call = Notification::new(Topic::new("com.example.app.voip")?, payload);   // up to 5120 bytes
call.push_type = PushType::Voip;
```

FCM (feature `fcm`):

```rust
use chrono_push::fcm::{self, Message, RegistrationToken, ServiceAccountKey, TokenCache};

let key = ServiceAccountKey::from_json(&std::fs::read_to_string("service-account.json")?)?;
let mut cache = TokenCache::new();                                         // keep one, behind your lock

if cache.fresh(now).is_none() {                                       // about once an hour
    let request = fcm::build_token_request(&key, now)?;               // POST to oauth2.googleapis.com
    let answer = my_http_client_send(request).await;
    cache.store(fcm::parse_token_response(&answer, now)?);
}
let token = cache.fresh(now).ok_or("expired")?;

// An incoming call: data only, priority HIGH, ttl 0.
let message = Message::call([("type".to_string(), "call".to_string())]);
// A visible notification in a channel the app created: Message::notification("Title", "Body").channel_id("chat")
let request = fcm::build_request(key.project_id(), token, &RegistrationToken::new(registration_token)?, &message)?;
let response = my_http_client_send(request).await;
let outcome = fcm::classify(&response);
```

A connection that never got an answer is `Outcome::transport_failure()`, which is a retry.

To try it against a real service: `cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth>` and `cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token>` and `cargo run --example fcm_send --features reqwest,fcm -- <service-account.json> <registration token>`.

## Answer table

| Service | Status | Outcome |
|---|---|---|
| Web Push | 2xx | `Delivered` |
| Web Push | 404, 410 | `Expired(Gone)` |
| Web Push | 429, 5xx | `Retry` (reads `Retry-After` in seconds) |
| Web Push | 401, 403 | `KeyRejected` |
| Web Push | other | `Rejected` |
| APNs | 2xx | `Delivered` |
| APNs | 410, or reason `Unregistered` | `Expired(Unregistered)` |
| APNs | 403 | `KeyRejected` with the reason; make a new provider token only for `ExpiredProviderToken` and `InvalidProviderToken` (`ApnsReason::is_provider_token`) |
| APNs | 429, 5xx | `Retry` |
| APNs | other, including 400 `BadDeviceToken` | `Rejected` with the reason |
| FCM | 2xx | `Delivered` |
| FCM | `UNREGISTERED` (404) | `Expired(Unregistered)` |
| FCM | `UNAVAILABLE` (503), `INTERNAL` (500), or 429 and 5xx without a code | `Retry` (reads `Retry-After` in seconds) |
| FCM | `QUOTA_EXCEEDED` (429) | `Retry`, after `Retry-After` or 60 seconds |
| FCM | `THIRD_PARTY_AUTH_ERROR` (401), any 401 | `KeyRejected` (drop the access token and fetch a new one) |
| FCM | `INVALID_ARGUMENT` (400), `SENDER_ID_MISMATCH` (403), `THIRD_PARTY_PERMISSION_DENIED` (403), a 403 without a code, other | `Rejected` with the code |

A bare 404 without `UNREGISTERED` (a wrong project id, for one) is `Rejected`, so a wrong setting never deletes tokens. `SENDER_ID_MISMATCH` is `Rejected` for the same reason, and so is APNs `BadDeviceToken`, which also comes back for a token of the other environment (a sandbox token sent to production).

## APNs topic suffixes

From Apple's "Sending notification requests to APNs". `build_request` returns `Error::InvalidInput` when the topic does not end with the suffix of its push type.

| Push type | `apns-topic` | Body limit |
|---|---|---|
| `Alert`, `Background` | the bundle id | 4096 |
| `Mdm` | the topic of the MDM push certificate (no suffix check) | 4096 |
| `Voip` | `<bundle>.voip` | 5120 |
| `Location` | `<bundle>.location-query` | 4096 |
| `Complication` | `<bundle>.complication` | 4096 |
| `FileProvider` | `<bundle>.pushkit.fileprovider` | 4096 |
| `LiveActivity` | `<bundle>.push-type.liveactivity` | 4096 |
| `PushToTalk` | `<bundle>.voip-ptt` | 4096 |

## Endpoint policy

| Allowed | Refused |
|---|---|
| `fcm.googleapis.com`, `updates.push.services.mozilla.com`, `*.push.apple.com`, `*.notify.windows.com` over https on port 443 | http, other ports, `user:pass@`, IP addresses (also `2130706433`, `[::1]`), a trailing dot, look-alikes such as `evilfcm.googleapis.com.example`, endpoints over 2048 bytes |

## Development

The gate runs locally; GitHub Actions are not used. Install it once with `lefthook install`: pre-commit checks signature headers, `cargo fmt` and clippy, and pre-push runs `scripts/check.sh` (signature headers, line count, fmt, clippy with every feature set, test, doc, deny). See [CONTRIBUTING.md](CONTRIBUTING.md).

```sh
scripts/check.sh
```

The Web Push encryption is checked against the values of RFC 8291 appendix A.

## License

MIT OR Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
