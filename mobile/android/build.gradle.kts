plugins {
    // AGP 9.5.3 + Kotlin 2.4.21 are the versions Servo's Android library
    // (the pinned AAR the servo flavor links) is built with; its AAR
    // metadata requires compileSdk 37.2. AGP 9 carries built-in Kotlin,
    // so only the Compose compiler plugin is applied on top.
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
