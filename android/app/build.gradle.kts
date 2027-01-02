import java.awt.image.BufferedImage
import java.util.Base64
import javax.imageio.ImageIO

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
        // Nomor versi naik tiap build CI: GitHub Actions selalu mengisi
        // GITHUB_RUN_NUMBER, jadi versionCode/versionName naik sendiri
        // tanpa workflow harus diubah. Cadangan 40 = build sesudah run
        // #39 terakhir yang terpasang di HP Kukuh.
        val buildNumber = System.getenv("VERSION_CODE")?.toIntOrNull()
            ?: System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull() ?: 40
        versionCode = buildNumber
        versionName = System.getenv("VERSION_NAME") ?: "1.0.$buildNumber"
    }

    // Kunci rilis tetap dari GitHub Secrets (tidak pernah di-commit).
    // Tanpa env ini build release tidak tertandatangani kunci tetap.
    signingConfigs {
        create("release") {
            val ksPath = System.getenv("KEYSTORE_PATH")
            if (!ksPath.isNullOrBlank()) {
                storeFile = file(ksPath)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS") ?: "museroom"
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
        debug {
            // Build debug hanya untuk uji lokal, bukan untuk dibagikan:
            // tanda tangannya berubah tiap mesin CI.
        }
    }
    packaging {
        // libwireproxy.so harus diekstrak ke nativeLibraryDir supaya bisa
        // dieksekusi sebagai proses tunnel per akun (lihat VpnTunnel.kt).
        jniLibs.useLegacyPackaging = true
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
    implementation("androidx.core:core:1.13.1")
}

// Ikon pintu persis potongan logo final Kukuh disimpan sebagai base64 teks
// (konektor GitHub hanya bisa push teks), didecode ulang jadi PNG ikon
// sebelum build. Bukan gambar ulang.
val decodeExactIcon by tasks.registering {
    doLast {
        val b64 = file("../assets/museroom-door-icon-exact.png.b64")
        if (b64.exists()) {
            val bytes = Base64.getMimeDecoder()
                .decode(b64.readText())
            val src = ImageIO.read(bytes.inputStream())
            fun writePng(path: String, size: Int) {
                val out = file(path)
                out.parentFile.mkdirs()
                val img = BufferedImage(
                    size, size, BufferedImage.TYPE_INT_RGB
                )
                val g = img.createGraphics()
                g.drawImage(src, 0, 0, size, size, null)
                g.dispose()
                ImageIO.write(img, "png", out)
            }
            writePng("src/main/res/drawable-nodpi/ic_launcher_foreground.png", 432)
            mapOf(
                "mdpi" to 48, "hdpi" to 72, "xhdpi" to 96,
                "xxhdpi" to 144, "xxxhdpi" to 192
            ).forEach { (dens, size) ->
                writePng("src/main/res/mipmap-$dens/ic_launcher.png", size)
                writePng("src/main/res/mipmap-$dens/ic_launcher_round.png", size)
            }
        }
    }
}
tasks.named("preBuild") { dependsOn(decodeExactIcon) }

// Bailian staging wireproxy (lihat BAILIAN-WIREPROXY.md dan
// tools/build-wireproxy.sh): sumber terpin, smoke, cross-build jniLibs.
val buildWireproxy by tasks.registering(Exec::class) {
    commandLine(
        "bash",
        file("../tools/build-wireproxy.sh").absolutePath,
        projectDir.absolutePath
    )
}
tasks.named("preBuild") { dependsOn(buildWireproxy) }

// Logo asli (lockup ada teks + pintu) dan gambar panduan disimpan base64
// teks (konektor GitHub hanya bisa push teks), didecode ulang jadi aset
// sebelum build oleh tools/decode-logo-guide.py. Piksel logo tidak diubah.
val decodeLogoAndGuide by tasks.registering(Exec::class) {
    commandLine(
        "python3",
        file("../tools/decode-logo-guide.py").absolutePath
    )
}
tasks.named("preBuild") { dependsOn(decodeLogoAndGuide) }
