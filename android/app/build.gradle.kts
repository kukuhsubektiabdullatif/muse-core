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

// Bailian staging wireproxy (lihat BAILIAN-WIREPROXY.md): dibangun dari
// sumber terpin commit di CI, smoke proxy lokal dulu, lalu cross-build
// Android ke jniLibs. Tanpa Go/git di mesin lokal, tugas dilewati dengan
// peringatan dan APK tetap jadi (jalur VPN menampilkan pesan komponen
// tidak ada, jalur proxy/tanpa-proxy tidak terpengaruh).
val buildWireproxy by tasks.registering {
    val arm64Out = file("src/main/jniLibs/arm64-v8a/libwireproxy.so")
    val x64Out = file("src/main/jniLibs/x86_64/libwireproxy.so")
    outputs.files(arm64Out, x64Out)
    doLast {
        fun run(vararg cmd: String, dir: java.io.File? = null, env: Map<String, String> = emptyMap()): Int {
            val pb = ProcessBuilder(*cmd).redirectErrorStream(true)
            if (dir != null) pb.directory(dir)
            pb.environment().putAll(env)
            val proc = pb.start()
            proc.inputStream.bufferedReader().forEachLine { println(it) }
            return proc.waitFor()
        }
        if (run("go", "version") != 0 || run("git", "--version") != 0) {
            println("PERINGATAN: Go/git tidak ada, libwireproxy.so tidak dibangun.")
            return@doLast
        }
        val src = java.io.File("/tmp/wireproxy-museroom")
        if (!src.exists()) {
            check(run("git", "clone", "https://github.com/windtf/wireproxy.git", src.absolutePath) == 0) {
                "clone wireproxy gagal"
            }
        }
        check(run("git", "checkout", "e00074911d2e8b23bac6b74703fa1a2b522cff2b", dir = src) == 0) {
            "checkout wireproxy terpin gagal"
        }
        // Smoke linux/amd64: proses hidup dan proxy HTTP lokal mendengar.
        check(run("go", "build", "-trimpath", "-o", "/tmp/wireproxy-linux", "./cmd/wireproxy",
            dir = src, env = mapOf("CGO_ENABLED" to "0")) == 0) { "build smoke wireproxy gagal" }
        // Kunci smoke sungguhan (X25519) digenerate Go, bukan kunci nol
        // yang ditolak WireGuard. Hanya untuk smoke CI, bukan rahasia.
        val keygen = java.io.File("/tmp/wireproxy-keygen.go")
        keygen.writeText(
            "package main\n" +
            "import (\"crypto/ecdh\"; \"crypto/rand\"; \"encoding/base64\"; \"fmt\")\n" +
            "func main() {\n" +
            "  for i := 0; i < 2; i++ {\n" +
            "    k, _ := ecdh.X25519().GenerateKey(rand.Reader)\n" +
            "    fmt.Println(base64.StdEncoding.EncodeToString(k.Bytes()))\n" +
            "    fmt.Println(base64.StdEncoding.EncodeToString(k.PublicKey().Bytes()))\n" +
            "  }\n" +
            "}\n"
        )
        val keyProc = ProcessBuilder("go", "run", keygen.absolutePath)
            .redirectErrorStream(true).start()
        val keys = keyProc.inputStream.bufferedReader().readLines()
            .map { it.trim() }.filter { it.length in 42..44 }
        check(keyProc.waitFor() == 0 && keys.size >= 3) { "generate kunci smoke gagal" }
        val smokeConf = java.io.File("/tmp/wireproxy-smoke.conf")
        smokeConf.writeText(
            "[Interface]\n" +
            "PrivateKey = " + keys[0] + "\n" +
            "Address = 10.200.200.2/32\n" +
            "DNS = 1.1.1.1\n" +
            "[Peer]\n" +
            "PublicKey = " + keys[3] + "\n" +
            "AllowedIPs = 0.0.0.0/0\n" +
            "Endpoint = 127.0.0.1:51820\n" +
            "PersistentKeepalive = 25\n" +
            "[http]\n" +
            "BindAddress = 127.0.0.1:25345\n"
        )
        val smokeLog = java.io.File("/tmp/wireproxy-smoke.log")
        val smoke = ProcessBuilder("/tmp/wireproxy-linux", "-c", smokeConf.absolutePath)
            .redirectErrorStream(true)
            .redirectOutput(smokeLog)
            .start()
        try {
            var listening = false
            repeat(50) {
                if (!listening) {
                    try {
                        java.net.Socket("127.0.0.1", 25345).use { listening = true }
                    } catch (e: Exception) {
                        Thread.sleep(200)
                    }
                }
            }
            if (!listening || !smoke.isAlive) {
                println("log smoke wireproxy:\n" + smokeLog.readText().take(2000))
            }
            check(listening && smoke.isAlive) { "smoke wireproxy: proxy lokal tidak mendengar" }
            println("smoke wireproxy OK: proxy HTTP lokal mendengar di 127.0.0.1:25345")
        } finally {
            smoke.destroy()
        }
        arm64Out.parentFile.mkdirs(); x64Out.parentFile.mkdirs()
        check(run("go", "build", "-trimpath", "-ldflags", "-s -w", "-o", arm64Out.absolutePath,
            "./cmd/wireproxy", dir = src,
            env = mapOf("CGO_ENABLED" to "0", "GOOS" to "android", "GOARCH" to "arm64")) == 0) {
            "cross-build wireproxy arm64 gagal"
        }
        check(run("go", "build", "-trimpath", "-ldflags", "-s -w", "-o", x64Out.absolutePath,
            "./cmd/wireproxy", dir = src,
            env = mapOf("CGO_ENABLED" to "0", "GOOS" to "android", "GOARCH" to "amd64")) == 0) {
            "cross-build wireproxy x86_64 gagal"
        }
        println("libwireproxy.so arm64=${arm64Out.length()} byte x86_64=${x64Out.length()} byte")
    }
}
tasks.named("preBuild") { dependsOn(buildWireproxy) }
