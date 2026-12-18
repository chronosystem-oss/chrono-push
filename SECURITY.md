# Security policy

## Supported versions

chrono-push is pre-release. Until 1.0, only the latest commit on `main` receives security fixes.

| Version | Supported |
|---|---|
| 0.1.x (latest `main`) | Yes |
| Older | No |

## Reporting a vulnerability

Please do not open a public issue for security problems.

Report it through GitHub private vulnerability reporting instead: on the [repository](https://github.com/chronosystem-oss/chrono-push), open the Security tab and choose "Report a vulnerability". The report is visible only to you and the maintainers.

Include what you can of: the affected commit, the input that reproduces the problem, and the impact you expect. We aim to acknowledge reports within 5 working days and to agree on a disclosure date with you; credit is given unless you prefer not.

## Scope and design assumptions

- chrono-push builds requests and classifies answers; it opens no connection. TLS, timeouts, DNS pinning and egress rules are the product's business
- The endpoint policy refuses anything but `https` on port 443 to the known push services, so a subscription cannot make a product call an internal address
- Keys and tokens are wiped on drop (`zeroize`) and hidden in `Debug`; the product's secret store keeps the VAPID key and the `.p8` file
- `#![forbid(unsafe_code)]`; crypto is `aws-lc-rs`; dependencies are checked with `cargo deny` (licences and RustSec)

In scope: the library's request building, encryption, token signing, endpoint policy and answer classification. Out of scope: the examples' use of `reqwest`, the product's storage of subscriptions and secrets, and bugs in push services (report those to the vendor).
