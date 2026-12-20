/*
 * chrono-push
 * build.gradle.kts
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

plugins { id("com.android.application") }
android {
    namespace = "probe"
    compileSdk = 37
    defaultConfig {
        applicationId = providers.gradleProperty("probeApplicationId").get()
        minSdk = 29
        targetSdk = 37
    }
}
dependencies {
    implementation(platform("com.google.firebase:firebase-bom:35.3.0"))
    implementation("com.google.firebase:firebase-messaging")
}
