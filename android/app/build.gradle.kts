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
// sebelum build. Piksel logo tidak diubah, bukan gambar ulang.
val decodeLogoAndGuide by tasks.registering {
    doLast {
        fun decodeTo(b64Path: String, outPath: String) {
            val b64 = file(b64Path)
            if (!b64.exists()) return
            val out = file(outPath)
            out.parentFile.mkdirs()
            out.writeBytes(Base64.getMimeDecoder().decode(b64.readText()))
        }
        decodeTo("../assets/logo-lockup-crop.png.b64", "src/main/assets/logo_lockup.png")
        decodeTo("../assets/museroom-door-icon-exact.png.b64", "src/main/assets/logo_door.png")
        val zipB64 = file("../assets/guide-images.zip.b64")
        if (zipB64.exists()) {
            val bytes = Base64.getMimeDecoder().decode(zipB64.readText())
            val guideDir = file("src/main/assets/guide").apply { mkdirs() }
            java.util.zip.ZipInputStream(bytes.inputStream()).use { zip ->
                var entry = zip.nextEntry
                while (entry != null) {
                    if (!entry.isDirectory) {
                        val out = File(guideDir, File(entry.name).name)
                        out.writeBytes(zip.readBytes())
                    }
                    entry = zip.nextEntry
                }
            }
        }
    }
}
tasks.named("preBuild") { dependsOn(decodeLogoAndGuide) }
