# Contributing to chrono-push

Thank you for your interest. chrono-push is small on purpose: it builds push requests and reads the answers, and does no I/O. Changes are kept focused and tested.

## Before you start

- Open an issue to discuss anything larger than a bug fix
- Security problems: follow [SECURITY.md](SECURITY.md); do not use the issue tracker
- chrono-push must stay sans-IO: no HTTP client, no async runtime, no clock, no database in the library. Proposals that add one will not be accepted (the `reqwest` feature exists only for the examples)

## Development

Requirements: Rust 1.100.1 (pinned in `rust-toolchain.toml`). No C toolchain beyond what `aws-lc-rs` needs.

The gate runs locally; GitHub Actions are not used. Install it once with `lefthook install`: pre-commit checks signature headers, `cargo fmt` and clippy, and pre-push runs `scripts/check.sh`. The publish check needs `gitleaks` (`brew install gitleaks`).

```sh
cargo test --all-features
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo deny check                             # licences, advisories, bans (deny.toml)
scripts/check_publish.sh                     # secrets (gitleaks), private paths, AI attribution in commits
scripts/check.sh                             # all of the above, as pre-push runs it
```

## Guidelines

- Every source file starts with the signature header that `scripts/check_source_signatures.py` checks. That script is a byte-identical copy shared across our repositories; do not edit it here
- Dependencies must be permissively licensed and pass `cargo deny check`; give a reason for each new one in the pull request. Crypto is `aws-lc-rs` only
- No `unsafe`; no panics in the library (`unwrap`, `expect` and `panic!` are lints); malformed input returns an error with a reason a person can act on
- Time is an argument (a `UnixTime`); secrets are wiped on drop and never appear in `Debug`
- Values with a rule are types that check once when made (`Topic`, `DeviceToken`, `ProjectId`, `UnixTime`), kinds of answers are enums, and limits and HTTP statuses are named constants
- A `.rs` file stays within 400 lines (`scripts/check_line_count.sh`); tests live in `<module>/tests.rs`
- Tests for new behaviour; crypto changes need a known-answer test from the RFC or the vendor's documentation
- Example data uses `example.com` (RFC 2606)

## License

chrono-push is licensed under either of the Apache License, Version 2.0 (LICENSE-APACHE) or the MIT license (LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
