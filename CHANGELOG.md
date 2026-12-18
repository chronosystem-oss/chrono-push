# Changelog

## Unreleased

- Use the shared open-source signature header (SPDX `MIT OR Apache-2.0`, no reservation of rights) and check it with `scripts/check_source_signatures.py`.
- Add the full local gate `scripts/check.sh` (signature headers, fmt, clippy with every feature set, test, doc, deny), run before push by lefthook.
- Turn on `clippy::pedantic` and the `[lints]` table; document the errors of every public function returning `Result` and mark pure functions `#[must_use]`.
- The examples return errors instead of panicking.
- Add `rustfmt.toml`, `CONTRIBUTING.md`, `SECURITY.md` and a Japanese README.

## 0.1.0 (2026-12-17)

- Web Push: VAPID keys and ES256 tokens (RFC 8292), `aes128gcm` encryption (RFC 8291), the request with `TTL`, `Urgency` and `Topic`.
- APNs: `.p8` keys, provider tokens refreshed every 20 minutes, the request with the `apns-*` headers.
- Endpoint policy and answer classification for both services.
