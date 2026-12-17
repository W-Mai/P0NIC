import java.io.File

plugins {
    id("com.android.application")
}

fun readCargoVersion(): String {
    val override = providers.gradleProperty("p0nicVersion").orNull
    if (!override.isNullOrBlank()) return override.trim()
    val cargo = rootProject.file("../../Cargo.toml")
    if (cargo.exists()) {
        val line = cargo.readLines().firstOrNull { it.trimStart().startsWith("version") }
        val match = line?.let { Regex("\"([^\"]+)\"").find(it)?.groupValues?.get(1) }
        if (!match.isNullOrBlank()) return match
    }
    return "0.16.1"
}

fun computeVersionCode(ver: String): Int {
    val parts = ver.substringBefore('-').split('.').mapNotNull { it.toIntOrNull() }
    val major = parts.getOrElse(0) { 0 }
    val minor = parts.getOrElse(1) { 16 }
    val patch = parts.getOrElse(2) { 0 }
    return (major * 10000 + minor * 100 + patch).coerceAtLeast(1)
}

val appVersionName = readCargoVersion()
val appVersionCode = computeVersionCode(appVersionName)

android {
    namespace = "host.benign.p0nic"
    compileSdk = 35

    defaultConfig {
        applicationId = "host.benign.p0nic"
        minSdk = 26
        targetSdk = 35
        versionCode = appVersionCode
        versionName = appVersionName

        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    signingConfigs {
        val ksPath = System.getenv("P0NIC_ANDROID_KEYSTORE")
        if (!ksPath.isNullOrBlank() && File(ksPath).exists()) {
            create("release") {
                storeFile = File(ksPath)
                storePassword = System.getenv("P0NIC_ANDROID_KEYSTORE_PASSWORD") ?: ""
                keyAlias = System.getenv("P0NIC_ANDROID_KEY_ALIAS") ?: "p0nic"
                keyPassword = System.getenv("P0NIC_ANDROID_KEY_PASSWORD") ?: ""
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
        debug {
            isDebuggable = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
