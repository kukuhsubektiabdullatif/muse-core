plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "id.museroom.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "id.museroom.app"
        // Android 9+: WebView.setDataDirectorySuffix per proses akun.
        minSdk = 28
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0-bukti"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
        debug {
            // Tahap uji bukti: APK debug supaya bisa langsung dipasang sideload.
            // Rilis resmi nanti memakai keystore Kukuh lewat GitHub Secrets.
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.12.1")
}
