import java.net.URI
import java.security.MessageDigest

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val repoRoot = rootProject.projectDir.parentFile.parentFile
val generatedAssets = layout.buildDirectory.dir("generated/mobile-assets").get().asFile

val installMobileAssets = tasks.register<Exec>("installMobileAssets") {
    workingDir = repoRoot
    val dest = generatedAssets.absolutePath
    commandLine("sh", repoRoot.resolve("tools/install-mobile-assets.sh").absolutePath, dest)
    inputs.file(repoRoot.resolve("VERSION.md"))
    inputs.file(repoRoot.resolve("tools/install-mobile-assets.sh"))
    inputs.dir(repoRoot.resolve("assets/fonts/roboto"))
    inputs.file(repoRoot.resolve("assets/brand/png/logo-512.png"))
    inputs.file(repoRoot.resolve("assets/brand/png/mark-64.png"))
    outputs.dir(generatedAssets)
}

// The servo flavor links the real Servo engine: the official Servo
// Android library (org.servo.servoview + libservoshell.so, arm64) from
// the Servo v0.9.0 release. The 40 MB AAR is not committed; it is
// downloaded once into app/libs/ and verified against the release
// SHA-256 before any servo variant compiles.
val servoAarName = "servo-aarch64-android-0.9.0.aar"
val servoAarUrl =
    "https://github.com/servo/servo/releases/download/v0.9.0/servo-aarch64-android.aar"
val servoAarSha256 = "a0d405b1a1eb008ce06b00d16ef9d1b459ab621bf0d5b564c9e079243b5736da"
val servoAarFile = layout.projectDirectory.file("libs/$servoAarName").asFile

fun sha256(file: java.io.File): String =
    MessageDigest.getInstance("SHA-256").digest(file.readBytes())
        .joinToString("") { "%02x".format(it) }

val downloadServoAar = tasks.register("downloadServoAar") {
    outputs.file(servoAarFile)
    doLast {
        if (servoAarFile.isFile && sha256(servoAarFile) == servoAarSha256) {
            return@doLast
        }
        servoAarFile.parentFile.mkdirs()
        val tmp = servoAarFile.resolveSibling("$servoAarName.part")
        URI(servoAarUrl).toURL().openStream().use { input ->
            tmp.outputStream().use { output -> input.copyTo(output) }
        }
        val actual = sha256(tmp)
        check(actual == servoAarSha256) {
            "Servo AAR checksum mismatch: expected $servoAarSha256, got $actual"
        }
        tmp.renameTo(servoAarFile)
    }
}

android {
    namespace = "org.mithu.mini"
    // Servo's AAR metadata requires compileSdk 37.2.
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "org.mithu.mini"
        minSdk = 26
        targetSdk = 35
        versionCode = 3015
        versionName = "0.3.15"
    }

    flavorDimensions += "engine"
    productFlavors {
        create("mini") {
            dimension = "engine"
            applicationId = "org.mithu.mini"
            resValue("string", "app_name", "Mithu Mini")
        }
        create("servo") {
            dimension = "engine"
            applicationId = "org.mithu.servo"
            resValue("string", "app_name", "Mithu")
            // Servo's Android library requires API 29 and ships arm64 only.
            minSdk = 29
            ndk {
                abiFilters += "arm64-v8a"
            }
        }
    }

    buildFeatures {
        // Flavor app_name values (Mithu / Mithu Mini).
        resValues = true
    }
    buildTypes {
        release {
            // Release APKs (not debug builds) ship in GitHub releases:
            // R8 + resource shrinking keep Mini small again. Signed
            // with the debug key so the APKs stay directly installable
            // for sideloading until a release keystore exists.
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
    packaging {
        jniLibs {
            // Compress libservoshell.so inside the APK (extracted on
            // install): 90 MB stored -> ~38 MB download.
            useLegacyPackaging = true
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets.named("main") {
        assets.srcDir(generatedAssets)
        res.srcDir(repoRoot.resolve("assets/android/res"))
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

tasks.named("preBuild").configure {
    dependsOn(installMobileAssets)
}
tasks.matching { it.name.startsWith("preServo") }.configureEach {
    dependsOn(downloadServoAar)
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.7.0")
    // Compose UI is Servo-only; carrying it in Mini doubled its APK
    // size. The Compose compiler plugin runs on every variant and
    // demands a runtime on the classpath, so Mini gets the small
    // runtime artifact only (R8 strips it from the release APK).
    "miniImplementation"("androidx.compose.runtime:runtime:1.12.0")
    "servoImplementation"("androidx.compose.ui:ui:1.12.0")
    // Mini renders with the system WebView; the servo flavor must not
    // carry it, so this stays a mini-only dependency.
    "miniImplementation"("androidx.webkit:webkit:1.12.1")
    // Servo engine + the Compose surface its embedding API is built on.
    // Versions match Servo v0.9.0's own Android build.
    "servoImplementation"(files(servoAarFile))
    "servoImplementation"("androidx.activity:activity-compose:1.13.0")
    "servoImplementation"("androidx.compose.foundation:foundation:1.12.0")
}
