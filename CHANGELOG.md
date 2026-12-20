# Changelog

## 0.4.0 (2026-12-20)

- Breaking: `Outcome::KeyRejected` is `KeyRejected { status, reason }`, like `Rejected`. APNs gives its `reason`, FCM its code; Web Push has none. Match `Outcome::KeyRejected { .. }` where `Outcome::KeyRejected` was matched.
- APNs: `ApnsReason::is_provider_token` says when a new provider token fixes a 403 (`ExpiredProviderToken`, `InvalidProviderToken`). Other 403 reasons repeat with a new token, and new tokens made too often give `TooManyProviderTokenUpdates`.
- `aws-lc-rs` is used without its default features (only `aws-lc-sys`), so a product's own feature choice is kept and `untrusted` is no longer pulled in.

## 0.3.1 (2026-12-20)

- FCM: an empty notification title or body is left out of the JSON instead of being sent as `""`.

## 0.3.0 (2026-12-20)

Typed API. The answer tables, the limits and the crypto are the same as 0.2.0; what changes is that kinds are enums, values that have a rule are types checked once when made, and limits are named constants.

- Breaking: old API to new API.

| 0.2.0 | 0.3.0 |
|---|---|
| `Outcome::Expired(&'static str)` (`"gone"`, `"unregistered"`) | `Outcome::Expired(ExpiredReason)` (`Gone`, `Unregistered`; `Display` gives the old text) |
| `Outcome::Rejected { reason: Option<String> }` | `reason: Option<Reason>`: `Reason::Apns(ApnsReason)`, `Reason::Fcm(FcmErrorCode)`, `Reason::Status(String)`; `Display` gives the service's own name; a name not in Apple's or Google's list is `Other(String)` |
| key id and team id as `&str` in `ProviderToken::new(key, &str, &str) -> Result` | `apns::KeyId` and `apns::TeamId`; `ProviderToken::new(key, KeyId, TeamId) -> Self` |
| `Notification::topic: String`, `Notification::new(&str, ..)` | `apns::Topic` (`Topic::new`, `Topic::for_push_type`, `Topic::check_push_type`); `Notification::new(Topic, ..)`. A topic that is not header-safe is refused when the `Topic` is made |
| `apns::build_request(&str, ..)` | `apns::build_request(&DeviceToken, ..)`; `DeviceToken::new` checks 1 to 200 hex digits; `Debug` hides it |
| `Expiration::At(u64)` | `Expiration::At(UnixTime)`; a time before 1970 gives `Error::InvalidInput` |
| `now_unix: i64` in `ProviderToken::get`, `vapid_header`, `webpush::build_request`, `fcm::build_token_request`, `fcm::parse_token_response`, `TokenCache::fresh`, `AccessToken::is_fresh` | `UnixTime` (`UnixTime::new(secs)`, `as_secs`, `+ i64`, `- i64`, `- UnixTime`) |
| `ProviderToken::issued_at() -> Option<i64>`, `AccessToken::expires_at() -> i64` | `Option<UnixTime>`, `UnixTime` |
| `fcm::Message` without `channel_id` | new public field `channel_id: Option<String>` (`android.notification.channel_id`): a struct literal must name it or use `..Default::default()` |
| `fcm::build_request(&str, .., &str, ..)`, `ServiceAccountKey::project_id() -> &str` | `fcm::build_request(&ProjectId, .., &RegistrationToken, ..)`, `project_id() -> &ProjectId`; `Debug` of `RegistrationToken` is hidden |

- New public items: `UnixTime`, `ExpiredReason`, `Reason`, `apns::{ApnsReason, KeyId, TeamId, Topic, DeviceToken, MAX_IDENTIFIER_LEN, MAX_DEVICE_TOKEN_LEN}`, `fcm::{FcmErrorCode, ProjectId, RegistrationToken, MAX_PROJECT_ID_LEN, MAX_REGISTRATION_TOKEN_LEN}`. Each value type has `new`, `FromStr`, `as_str` and `Display`.
- FCM: `Message::channel_id` (`android.notification.channel_id`, Android 8 and later), set with the `channel_id("..")` builder. It is valid only with a notification part and not empty; otherwise building the request returns `Error::InvalidInput`. A product no longer has to patch the built JSON.
- Limits (32, 200, 64 ...) and HTTP statuses (401, 403, 404, 410, 429, the 2xx and 5xx ranges) are named constants.
- Tests moved out of the sources into `<module>/tests.rs`. `scripts/check.sh` has a line count gate (`scripts/check_line_count.sh`): 400 lines per `.rs` file, with the exceptions in `scripts/line-count-exceptions.txt` (empty), which can only get smaller.

## 0.2.0 (2026-12-20)

- Breaking (behavior): APNs 400 `BadDeviceToken` is now `Rejected` with the reason, not `Expired("bad_device_token")`. Apple gives it for a token of the other environment too, so a server sending to the wrong environment deleted working tokens. Seen on a device on 2026-12-20 (`docs/evidence/2026-12-20-device.md`). A product that deleted on `Expired("bad_device_token")` now has to check the environment and delete on `Rejected` itself.
- `fcm_send` takes a `call` word; `examples/device-probe/` holds iOS and Android apps that log what they receive.
- APNs: `build_request` checks the topic suffix of each push type (`.voip`, `.location-query`, `.complication`, `.pushkit.fileprovider`, `.push-type.liveactivity`, `.voip-ptt`) and returns `Error::InvalidInput` for a bare bundle id. `PushType::topic_suffix` and `PushType::max_payload_len` are public.
- APNs: a `VoIP` body may be 5120 bytes (`MAX_VOIP_PAYLOAD_LEN`); the other push types stay at 4096. `Error::PayloadTooLarge` reports the limit of the push type.
- Add the `fcm` feature (off by default): `ServiceAccountKey`, `build_token_request`, `parse_token_response`, `AccessToken`, `TokenCache`, `Message`, `fcm::build_request` for HTTP v1 `messages:send`, and `outcome::classify_fcm`. Crypto stays aws-lc-rs (RS256); no new crate.
- FCM: only a 401 is `KeyRejected`; a 403 without an error code is `Rejected` so a disabled API does not loop on new tokens. `QUOTA_EXCEEDED` retries after `Retry-After` or 60 seconds. Data keys `gcm` and `gcm.*` are refused. A short-lived `AccessToken` is refreshed at half of its life.
- Add offline load tests (`tests/stress.rs`, run with `scripts/stress.sh`), the `live_probe` example (throwaway keys, a few requests, expects refusals) and the evidence in `docs/evidence/`.
- Add `Error::InvalidResponse`, for an answer that cannot be used (the token endpoint).
- `scripts/check.sh` runs clippy for the `fcm`-only feature set.
- Use the shared open-source signature header (SPDX `MIT OR Apache-2.0`, no reservation of rights) and check it with `scripts/check_source_signatures.py`.
- Add the full local gate `scripts/check.sh` (signature headers, fmt, clippy with every feature set, test, doc, deny), run before push by lefthook.
- Turn on `clippy::pedantic` and the `[lints]` table; document the errors of every public function returning `Result` and mark pure functions `#[must_use]`.
- The examples return errors instead of panicking.
- Add `rustfmt.toml`, `CONTRIBUTING.md`, `SECURITY.md` and a Japanese README.

## 0.1.0 (2026-12-17)

- Web Push: VAPID keys and ES256 tokens (RFC 8292), `aes128gcm` encryption (RFC 8291), the request with `TTL`, `Urgency` and `Topic`.
- APNs: `.p8` keys, provider tokens refreshed every 20 minutes, the request with the `apns-*` headers.
- Endpoint policy and answer classification for both services.
