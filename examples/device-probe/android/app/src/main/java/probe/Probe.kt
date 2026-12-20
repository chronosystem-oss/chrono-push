/*
 * chrono-push
 * Probe.kt
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

package probe

import android.app.Activity
import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.os.Bundle
import android.util.Log
import android.widget.TextView
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

const val TAG = "VOIPPROBE"

class ProbeApp : Application() {
    override fun onCreate() {
        super.onCreate()
        val options = FirebaseOptions.Builder()
            .setApplicationId(FirebaseValues.APP_ID)
            .setApiKey(FirebaseValues.API_KEY)
            .setProjectId(FirebaseValues.PROJECT_ID)
            .setGcmSenderId(FirebaseValues.SENDER_ID)
            .build()
        FirebaseApp.initializeApp(this, options)
        val channel = NotificationChannel("call", "Calls", NotificationManager.IMPORTANCE_HIGH)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        Log.i(TAG, "LAUNCHED")
    }
}

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply { text = "chrono-push FCM probe" })
        FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
            if (task.isSuccessful) Log.i(TAG, "FCM_TOKEN ${task.result}") else Log.i(TAG, "FCM_TOKEN_FAIL ${task.exception}")
        }
    }
}

class ProbeService : FirebaseMessagingService() {
    override fun onNewToken(token: String) = Log.i(TAG, "FCM_NEW_TOKEN ${token.length} chars").let { }

    override fun onMessageReceived(message: RemoteMessage) {
        Log.i(TAG, "FCM_RECEIVED priority=${message.priority} original=${message.originalPriority} data=${message.data}")
        val screen = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val notification = Notification.Builder(this, "call")
            .setSmallIcon(android.R.drawable.sym_call_incoming)
            .setContentTitle("chrono-push probe")
            .setContentText("incoming call")
            .setCategory(Notification.CATEGORY_CALL)
            .setFullScreenIntent(screen, true)
            .setTimeoutAfter(5000)
            .build()
        val manager = getSystemService(NotificationManager::class.java)
        manager.notify(1, notification)
        Log.i(TAG, "CALL_NOTIFIED enabled=${manager.areNotificationsEnabled()} fullScreen=${manager.canUseFullScreenIntent()}")
    }
}
