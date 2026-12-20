//
//  ProbeApp.swift
//  chrono-push
//
//  Created by Kimiharu Miyakoshi on 2026/12/20.
//  Copyright © 2003-2026 Chronosystem Co., Ltd.
//  SPDX-License-Identifier: MIT OR Apache-2.0
//

import CallKit
import PushKit
import SwiftUI

func log(_ line: String) {
    let stamped = "\(ISO8601DateFormatter().string(from: Date())) \(line)"
    print(stamped)
    fflush(stdout)
    NSLog("VOIPPROBE %@", stamped)
}

@main
struct ProbeApp: App {
    @UIApplicationDelegateAdaptor(Delegate.self) var delegate
    var body: some Scene { WindowGroup { Text("chrono-push VoIP probe") } }
}

final class Delegate: NSObject, UIApplicationDelegate, PKPushRegistryDelegate, CXProviderDelegate, @unchecked Sendable {
    let registry = PKPushRegistry(queue: .main)
    let provider = CXProvider(configuration: CXProviderConfiguration())

    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        provider.setDelegate(self, queue: nil)
        registry.delegate = self
        registry.desiredPushTypes = [.voIP]
        application.registerForRemoteNotifications()
        log("LAUNCHED")
        return true
    }

    func pushRegistry(_ registry: PKPushRegistry, didUpdate credentials: PKPushCredentials, for type: PKPushType) {
        log("VOIP_TOKEN \(credentials.token.map { String(format: "%02x", $0) }.joined())")
    }

    func pushRegistry(_ registry: PKPushRegistry, didReceiveIncomingPushWith payload: PKPushPayload, for type: PKPushType, completion: @escaping () -> Void) {
        log("VOIP_RECEIVED type=\(type.rawValue) payload=\(payload.dictionaryPayload)")
        let id = UUID()
        let update = CXCallUpdate()
        update.remoteHandle = CXHandle(type: .generic, value: "chrono-push probe")
        provider.reportNewIncomingCall(with: id, update: update) { error in
            log("CALL_REPORTED error=\(String(describing: error))")
            DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
                self.provider.reportCall(with: id, endedAt: nil, reason: .remoteEnded)
                log("CALL_ENDED")
                completion()
            }
        }
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        log("ALERT_TOKEN_OK bytes=\(deviceToken.count)")
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        log("ALERT_TOKEN_FAIL \(error)")
    }

    func providerDidReset(_ provider: CXProvider) {}
}
