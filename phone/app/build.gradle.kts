plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Releases are signed with a key kept outside the repository; without it they are signed like debug builds.
val keystore = System.getenv("POWER_KEYSTORE")

android {
    namespace = "com.power.phone"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.power.phone"
        minSdk = 29
        targetSdk = 36
        versionCode = 10
        versionName = "0.3.4"
    }
    signingConfigs {
        if (keystore != null) create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("POWER_KEYSTORE_PASSWORD")
            keyAlias = "power"
            keyPassword = System.getenv("POWER_KEYSTORE_PASSWORD")
        }
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (keystore != null) "release" else "debug")
        }
    }
    // The hologram's shader, shared with the settings page on the PC.
    sourceSets.getByName("main").assets.srcDir("../../src/widget/shader")
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    implementation("androidx.core:core:1.13.1") // the scanner uses it but does not bring it
    testImplementation("junit:junit:4.13.2")
}
