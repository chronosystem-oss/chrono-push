# chrono-push

[English](README.md) | 日本語

Web Push と APNs の送信の要求を組み立て 返ってきた答えの意味を判定する Rust のライブラリです。通信はしません。要求は自分の HTTP クライアントで 自分の外向きの通信の決まりに従って送ってください。

状態: 開発の初期段階 (バージョン 0.1) です。1.0 までに API が変わる可能性があります。crates.io には公開していないので git で参照し commit を固定してください (toolchain は `rust-toolchain.toml` で固定しています)。

## できること

| する | しない |
|---|---|
| Web Push: VAPID の鍵 (作る・PKCS#8 の読み書き)・ES256 のトークン (RFC 8292)・`aes128gcm` の暗号化 (RFC 8291)・`TTL` と `Urgency` と `Topic` のヘッダー | 接続を開く・HTTP クライアントや非同期ランタイムに依存する |
| APNs: `.p8` の鍵・20 分ごとに作り直すプロバイダートークン・`apns-*` のヘッダー・本番とサンドボックスのホスト | 購読・端末のトークン・キュー・再送を持つ (製品の DB と業務の役目) |
| 宛先の決まり: https・ポート 443・ユーザー情報なし・IP アドレスなし・FCM と Mozilla と Apple と Windows の Push のホストだけ | DNS を引く (外向きの層で住所を固定してください) |
| 答えの判定: 届いた・期限切れ・再送 (`Retry-After` 付き)・鍵の拒否・拒否 | FCM (Android) へ送る。2 つ目の利用者が要る時に `fcm` の feature を足します |
| 本文の大きさの上限 (どちらも 4096 バイト)・秘密は `zeroize` で消す・鍵とトークンと宛先のパスを隠す `Debug` | 秘密を保管する (VAPID の鍵と `.p8` は製品の秘密の置き場が持ちます) |

暗号は [aws-lc-rs](https://crates.io/crates/aws-lc-rs) (ES256・ECDH P-256・HKDF・AES-128-GCM) です。時刻はいつも引数 (`now_unix`) なので 試験に時計は要りません。

Cargo の feature: `webpush` と `apns` (どちらも既定で有効)。`reqwest` は 2 つの例のためだけにあります。

## 使い方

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

答えが返らなかった接続は `Outcome::transport_failure()` で 再送に当たります。

本物のサービスで試すには `cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth>` と `cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token>` を流します。

## 答えの表

| サービス | 状態 | 判定 |
|---|---|---|
| Web Push | 2xx | `Delivered` |
| Web Push | 404・410 | `Expired("gone")` |
| Web Push | 429・5xx | `Retry` (`Retry-After` の秒を読む) |
| Web Push | 401・403 | `KeyRejected` |
| Web Push | その他 | `Rejected` |
| APNs | 2xx | `Delivered` |
| APNs | 410 か 理由が `Unregistered` | `Expired("unregistered")` |
| APNs | 400 で `BadDeviceToken` | `Expired("bad_device_token")` |
| APNs | 403 | `KeyRejected` |
| APNs | 429・5xx | `Retry` |
| APNs | その他 | 理由付きの `Rejected` |

## 宛先の決まり

| 許す | 断る |
|---|---|
| `fcm.googleapis.com`・`updates.push.services.mozilla.com`・`*.push.apple.com`・`*.notify.windows.com` への https・ポート 443 | http・他のポート・`user:pass@`・IP アドレス (`2130706433` や `[::1]` も)・末尾の点・`evilfcm.googleapis.com.example` のような似せた名前・2048 バイトを超える宛先 |

## 開発

検査は手元で流します。GitHub Actions は使いません。`lefthook install` を 1 回流すと commit の前に見出しの署名・`cargo fmt`・clippy を push の前に `scripts/check.sh` (署名・fmt・全部の feature の組の clippy・試験・文書・deny) を流します。詳しくは [CONTRIBUTING.md](CONTRIBUTING.md) を見てください。

```sh
scripts/check.sh
```

Web Push の暗号化は RFC 8291 の付録 A の値で確かめています。

## ライセンス

MIT か Apache-2.0 のどちらかを選べます。`LICENSE-MIT` と `LICENSE-APACHE` を見てください。
