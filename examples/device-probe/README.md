# Device probes

Two small apps that receive a push on a real device and log it, so `apns_send` and `fcm_send` can be checked end to end. They are not part of the crate.

| App | What it does | Log tag |
|---|---|---|
| `ios/` | Registers with `PushKit` for VoIP, prints `VOIP_TOKEN`, reports each VoIP push to `CallKit` as an incoming call and ends it after 4 seconds | stdout and `VOIPPROBE` |
| `android/` | Prints the FCM registration token, shows a full-screen call notification for each data message | `VOIPPROBE` in logcat |

## iOS

```sh
cd examples/device-probe/ios
PROBE_BUNDLE_ID=<bundle id with push> PROBE_TEAM_ID=<team id> xcodegen
xcodebuild -project VoipProbe.xcodeproj -scheme VoipProbe -destination id=<udid> -derivedDataPath dd -allowProvisioningUpdates build
xcrun devicectl device install app --device <udid> dd/Build/Products/Debug-iphoneos/VoipProbe.app
xcrun devicectl device process launch --console --device <udid> <bundle id>
cargo run --example apns_send --features reqwest,apns -- <AuthKey.p8> <key id> <team id> <bundle id>.voip <VOIP_TOKEN> sandbox voip
```

`UIBackgroundModes` is in `Probe/Info.plist`: `INFOPLIST_KEY_UIBackgroundModes` is not written by Xcode, and without `voip` PushKit gives no token.

## Android

No Gradle wrapper is kept: use Gradle 9.x, which Android Gradle Plugin 9.3 needs. Kotlin comes from the plugin's built-in Kotlin, so no Kotlin plugin is applied.

```sh
cd examples/device-probe/android
cp app/src/main/java/probe/FirebaseValues.kt.example app/src/main/java/probe/FirebaseValues.kt   # fill in
gradle :app:assembleDebug -PprobeApplicationId=<package in google-services.json>
adb install -r app/build/outputs/apk/debug/app-debug.apk
adb shell pm grant <package> android.permission.POST_NOTIFICATIONS
adb shell am start -n <package>/probe.MainActivity
cargo run --example fcm_send --features reqwest,fcm -- <service-account.json> <FCM_TOKEN> call
```
