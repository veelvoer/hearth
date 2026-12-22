import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release signing: keys live outside the repo (~/.android) or come from CI environment variables.
val keyProps = Properties().apply {
    val f = file(System.getenv("CM_KEYSTORE_PROPS") ?: (System.getProperty("user.home") + "/.android/hearth-release.properties"))
    if (f.exists()) f.inputStream().use { load(it) }
}

android {
    namespace = "dev.voer.hearth"
    compileSdk = 35
    sourceSets { getByName("main") { assets.srcDir("../release-notes") } }   // the patch notes travel inside the app
    defaultConfig {
        applicationId = "dev.voer.hearth"
        minSdk = 29
        targetSdk = 35
        versionCode = 15147
        versionName = "1.51.47"
    }
    signingConfigs {
        if (!keyProps.isEmpty) create("release") {
            storeFile = file(keyProps.getProperty("storeFile")); storePassword = keyProps.getProperty("storePassword")
            keyAlias = keyProps.getProperty("keyAlias"); keyPassword = keyProps.getProperty("keyPassword")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.getByName(if (keyProps.isEmpty) "debug" else "release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
    buildFeatures { compose = true }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.09.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.work:work-runtime-ktx:2.10.5")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("com.google.android.gms:play-services-wearable:19.0.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")   // QR pairing: Google's scanner UI, needs no camera permission
    implementation("androidx.fragment:fragment-ktx:1.8.9")   // play services brings an old Fragment that release lint refuses   // only to hand your servers to the watch app
}
