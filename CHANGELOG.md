# Changelog

## Unreleased

- Breaking (behavior), next version 0.2.0: APNs 400 `BadDeviceToken` is now `Rejected` with the reason, not `Expired("bad_device_token")`. Apple gives it for a token of the other environment too, so a server sending to the wrong environment deleted working tokens. Seen on a device on 2026-12-20 (`docs/evidence/2026-12-20-device.md`). A product that deleted on `Expired("bad_device_token")` now has to check the environment and delete on `Rejected` itself.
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
