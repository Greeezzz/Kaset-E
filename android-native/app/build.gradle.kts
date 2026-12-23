plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "app.kaset.mobile"
    compileSdk = 35
    // Harus sama dengan NDK yang dipasang CI; dipakai juga oleh cargo-ndk.
    ndkVersion = "27.0.12077973"

    defaultConfig {
        applicationId = "app.kaset.mobile"
        minSdk = 26
        targetSdk = 35
        versionCode = 19
        versionName = "1.5.0"

        // Satu ABI saja: APK tidak membawa empat salinan Rust/JNA.
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    signingConfigs {
        create("release") {
            val ksPath = System.getenv("ANDROID_KEYSTORE_PATH")
                ?: project.findProperty("ANDROID_KEYSTORE_PATH")?.toString()
            val ksPass = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                ?: project.findProperty("ANDROID_KEYSTORE_PASSWORD")?.toString()
            val ksAlias = System.getenv("ANDROID_KEY_ALIAS")
                ?: project.findProperty("ANDROID_KEY_ALIAS")?.toString()
            val keyPass = System.getenv("ANDROID_KEY_PASSWORD")
                ?: project.findProperty("ANDROID_KEY_PASSWORD")?.toString()
                ?: ksPass

            if (!ksPath.isNullOrBlank()) {
                storeFile = file(ksPath)
            }
            storePassword = ksPass
            keyAlias = ksAlias
            keyPassword = keyPass
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    // Custom Tabs untuk OAuth Google (~40 KB, tanpa engine WebView sendiri).
    implementation("androidx.browser:browser:1.8.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    debugImplementation("androidx.compose.ui:ui-tooling")

    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    // Media3 disiapkan untuk A2; A1 hanya memastikan dependensi sudah masuk.
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-session:1.5.1")
    // MediaController mengembalikan ListenableFuture; deklarasikan eksplisit agar
    // tidak bergantung pada scope transitif POM Media3.
    implementation("com.google.guava:guava:33.3.1-android")

    implementation("io.coil-kt:coil-compose:2.7.0")

    // Runtime UniFFI memakai JNA untuk memuat libkaset_android_ffi.so.
    implementation("net.java.dev.jna:jna:5.14.0@aar")
}
