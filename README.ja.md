# chrono-push

[English](README.md) | 日本語

Web Push・APNs・FCM (Android) の送信の要求を組み立て 返ってきた答えの意味を判定する Rust のライブラリです。通信はしません。要求は自分の HTTP クライアントで 自分の外向きの通信の決まりに従って送ってください。

状態: 開発の初期段階 (バージョン 0.1) です。1.0 までに API が変わる可能性があります。crates.io には公開していないので git で参照し commit を固定してください (toolchain は `rust-toolchain.toml` で固定しています)。

## できること

| する | しない |
|---|---|
| Web Push: VAPID の鍵 (作る・PKCS#8 の読み書き)・ES256 のトークン (RFC 8292)・`aes128gcm` の暗号化 (RFC 8291)・`TTL` と `Urgency` と `Topic` のヘッダー | 接続を開く・HTTP クライアントや非同期ランタイムに依存する |
| APNs: `.p8` の鍵・20 分ごとに作り直すプロバイダートークン・`apns-*` のヘッダー・push type ごとの topic の接尾辞 (`VoIP` は `<bundle>.voip`)・本番とサンドボックスのホスト | 購読・端末のトークン・キュー・再送を持つ (製品の DB と業務の役目) |
| 宛先の決まり: https・ポート 443・ユーザー情報なし・IP アドレスなし・FCM と Mozilla と Apple と Windows の Push のホストだけ | DNS を引く (外向きの層で住所を固定してください) |
| FCM (Android・feature `fcm`): Google のサービスアカウントの鍵・OAuth 2.0 のアクセストークン (RS256 の JWT assertion・`TokenCache`)・HTTP v1 の `messages:send` (data・notification・`android.priority`・`ttl`・`collapse_key`・通知チャネル `android.notification.channel_id`) | アクセストークンを自分で取りに行く (トークンの要求は製品が自分のクライアントで送ります) |
| 答えの判定: 届いた・期限切れ・再送 (`Retry-After` 付き)・鍵の拒否・拒否 | 答えに従って動く (消す・再送する・知らせるのは製品の役目) |
| 本文の大きさの上限 (4096 バイト・`VoIP` は 5120・FCM の data と notification は 4096)・秘密は `zeroize` で消す・鍵とトークンと宛先のパスを隠す `Debug` | 秘密を保管する (VAPID の鍵・`.p8`・サービスアカウントの鍵は製品の秘密の置き場が持ちます) |

暗号は [aws-lc-rs](https://crates.io/crates/aws-lc-rs) (ES256・RS256・ECDH P-256・HKDF・AES-128-GCM) です。時刻はいつも引数 (下の `now` は `chrono_push::UnixTime`) なので 試験に時計は要りません。

Cargo の feature: `webpush` と `apns` (どちらも既定で有効) と `fcm` (既定は無効。`features = ["fcm"]`)。`reqwest` は例のためだけにあります。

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

APNs の `VoIP` (着信): topic は bundle id に `.voip` を付けたもので 接尾辞の無い bundle id は `build_request` が断ります。

```rust
use chrono_push::apns::{Notification, PushType, Topic};

let mut call = Notification::new(Topic::new("com.example.app.voip")?, payload);   // 5120 バイトまで
call.push_type = PushType::Voip;
```

FCM (feature `fcm`):

```rust
use chrono_push::fcm::{self, Message, RegistrationToken, ServiceAccountKey, TokenCache};

let key = ServiceAccountKey::from_json(&std::fs::read_to_string("service-account.json")?)?;
let mut cache = TokenCache::new();                                         // 1 つだけ持つ (製品の lock の中で)

if cache.fresh(now).is_none() {                                       // 約 1 時間に 1 回
    let request = fcm::build_token_request(&key, now)?;               // oauth2.googleapis.com へ POST
    let answer = my_http_client_send(request).await;
    cache.store(fcm::parse_token_response(&answer, now)?);
}
let token = cache.fresh(now).ok_or("expired")?;

// 着信: data だけ・priority HIGH・ttl 0
let message = Message::call([("type".to_string(), "call".to_string())]);
// A visible notification in a channel the app created: Message::notification("Title", "Body").channel_id("chat")
let request = fcm::build_request(key.project_id(), token, &RegistrationToken::new(registration_token)?, &message)?;
let response = my_http_client_send(request).await;
let outcome = fcm::classify(&response);
```

答えが返らなかった接続は `Outcome::transport_failure()` で 再送に当たります。

本物のサービスで試すには `cargo run --example webpush_send --features reqwest -- <endpoint> <p256dh> <auth>` と `cargo run --example apns_send --features reqwest -- <AuthKey.p8> <key id> <team id> <topic> <device token>` と `cargo run --example fcm_send --features reqwest,fcm -- <service-account.json> <registration token>` を流します。

## 答えの表

| サービス | 状態 | 判定 |
|---|---|---|
| Web Push | 2xx | `Delivered` |
| Web Push | 404・410 | `Expired(Gone)` |
| Web Push | 429・5xx | `Retry` (`Retry-After` の秒を読む) |
| Web Push | 401・403 | `KeyRejected` |
| Web Push | その他 | `Rejected` |
| APNs | 2xx | `Delivered` |
| APNs | 410 か 理由が `Unregistered` | `Expired(Unregistered)` |
| APNs | 403 | 理由付きの `KeyRejected`。provider token を作り直すのは `ExpiredProviderToken` と `InvalidProviderToken` の時だけ (`ApnsReason::is_provider_token`) |
| APNs | 429・5xx | `Retry` |
| APNs | その他 (400 の `BadDeviceToken` を含む) | 理由付きの `Rejected` |
| FCM | 2xx | `Delivered` |
| FCM | `UNREGISTERED` (404) | `Expired(Unregistered)` |
| FCM | `UNAVAILABLE` (503)・`INTERNAL` (500)・コード無しの 429 と 5xx | `Retry` (`Retry-After` の秒を読む) |
| FCM | `QUOTA_EXCEEDED` (429) | `Retry` (`Retry-After` か 60 秒) |
| FCM | `THIRD_PARTY_AUTH_ERROR` (401)・401 全部 | `KeyRejected` (アクセストークンを捨てて取り直す) |
| FCM | `INVALID_ARGUMENT` (400)・`SENDER_ID_MISMATCH` (403)・`THIRD_PARTY_PERMISSION_DENIED` (403)・コード無しの 403・その他 | コード付きの `Rejected` |

`UNREGISTERED` の無い 404 (たとえば project id の誤り) は `Rejected` です。設定の誤りでトークンを消さないためです。`SENDER_ID_MISMATCH` も同じ理由で `Rejected` にしています。APNs の `BadDeviceToken` も 別の環境のトークン (sandbox のトークンを本番へ送った) で返るので `Rejected` です。

## APNs の topic の接尾辞

Apple の "Sending notification requests to APNs" の決まりです。topic が push type の接尾辞で終わらないと `build_request` は `Error::InvalidInput` を返します。

| push type | `apns-topic` | 本文の上限 |
|---|---|---|
| `Alert`・`Background` | bundle id | 4096 |
| `Mdm` | MDM の push 証明書の topic (接尾辞は見ない) | 4096 |
| `Voip` | `<bundle>.voip` | 5120 |
| `Location` | `<bundle>.location-query` | 4096 |
| `Complication` | `<bundle>.complication` | 4096 |
| `FileProvider` | `<bundle>.pushkit.fileprovider` | 4096 |
| `LiveActivity` | `<bundle>.push-type.liveactivity` | 4096 |
| `PushToTalk` | `<bundle>.voip-ptt` | 4096 |

## 宛先の決まり

| 許す | 断る |
|---|---|
| `fcm.googleapis.com`・`updates.push.services.mozilla.com`・`*.push.apple.com`・`*.notify.windows.com` への https・ポート 443 | http・他のポート・`user:pass@`・IP アドレス (`2130706433` や `[::1]` も)・末尾の点・`evilfcm.googleapis.com.example` のような似せた名前・2048 バイトを超える宛先 |

## 開発

検査は手元で流します。GitHub Actions は使いません。`lefthook install` を 1 回流すと commit の前に見出しの署名・`cargo fmt`・clippy を push の前に `scripts/check.sh` (署名・行数・fmt・全部の feature の組の clippy・試験・文書・deny) を流します。詳しくは [CONTRIBUTING.md](CONTRIBUTING.md) を見てください。

```sh
scripts/check.sh
```

Web Push の暗号化は RFC 8291 の付録 A の値で確かめています。

## ライセンス

MIT か Apache-2.0 のどちらかを選べます。`LICENSE-MIT` と `LICENSE-APACHE` を見てください。
