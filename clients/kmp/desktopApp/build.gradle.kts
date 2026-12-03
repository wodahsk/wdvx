import org.gradle.api.tasks.Copy
import org.gradle.jvm.tasks.Jar

plugins {
    alias(libs.plugins.compose.multiplatform)
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

val desktopTarget = providers.gradleProperty("desktopTarget").orNull
require(desktopTarget == null || desktopTarget == "windows-x64") {
    "desktopTarget must be windows-x64 when specified."
}

val osName = System.getProperty("os.name")
val windowsTarget = desktopTarget == "windows-x64" || osName.startsWith("Windows", ignoreCase = true)
val macHost = osName.startsWith("Mac", ignoreCase = true)
val arm64Host = System.getProperty("os.arch").lowercase() in setOf("aarch64", "arm64")

val javaFxPlatform = when {
    windowsTarget -> "win"
    macHost -> if (arm64Host) "mac-aarch64" else "mac"
    else -> "linux"
}
val ffmpegPlatform = when {
    windowsTarget -> "windows-x86_64"
    macHost -> if (arm64Host) "macosx-arm64" else "macosx-x86_64"
    else -> if (arm64Host) "linux-arm64" else "linux-x86_64"
}
val javaFxVersion = libs.versions.javafx.get()
val composeVersion = libs.versions.composeMultiplatform.get()

kotlin {
    jvmToolchain(21)
}

tasks.named<Copy>("processResources") {
    from(rootProject.file("shared/src/commonMain/composeResources/files/po_token.html"))
    from(rootProject.file("../../app_icons/wdvx.png"))
}

dependencies {
    implementation(libs.nucleus.macos.ui)
    implementation("dev.nucleusframework:nucleus.decorated-window-tao:2.5.2")
    implementation("dev.nucleusframework:nucleus.media-control:2.5.2")
    implementation(project(":shared"))
    implementation(project(":network-storage-transports"))
    implementation(project(":network-storage-presentation"))
    implementation(project(":modules-runtime"))
    implementation(project(":modules-presentation"))
    implementation(project(":account-core"))
    implementation(project(":account-presentation"))
    implementation(project(":library-data"))
    implementation(project(":catalog-presentation"))
    implementation(project(":innertube"))
    implementation(project(":playback-core"))
    implementation(project(":playback-data"))
    implementation(project(":playback-presentation"))
    implementation(project(":lyrics-data"))
    implementation(project(":canvas"))
    implementation(project(":design-system"))
    implementation(project(":hig"))
    implementation(libs.haze)
    implementation(libs.haze.blur)
    implementation(libs.haze.blur.materials)
    implementation(libs.room.runtime)
    implementation(libs.koin.compose)
    implementation(libs.kotlinx.coroutines.core)
    implementation(libs.kotlinx.coroutines.swing)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.jna)
    implementation(libs.jetpackSfSymbols)
    implementation(libs.coil.compose)
    implementation(libs.coil.svg)
    implementation("sh.calvin.reorderable:reorderable:3.0.0")
    implementation("org.bytedeco:javacv:1.5.11")
    runtimeOnly("org.bytedeco:ffmpeg:7.1-1.5.11:$ffmpegPlatform")
    for (module in listOf("base", "graphics", "controls", "media", "swing", "web")) {
        implementation("org.openjfx:javafx-$module:$javaFxVersion:$javaFxPlatform") {
            // Each module is explicit so Maven's host profile cannot add the wrong native JARs.
            isTransitive = false
        }
    }
    implementation(
        if (desktopTarget == "windows-x64") "org.jetbrains.compose.desktop:desktop-jvm-windows-x64:$composeVersion"
        else compose.desktop.currentOs
    )
    testImplementation(kotlin("test"))
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation("org.jetbrains.compose.ui:ui-test-junit4:$composeVersion")
}

compose.desktop {
    application {
        mainClass = "com.convx.music.client.desktop.MainKt"
        nativeDistributions {
            packageName = "wdvx"
            packageVersion = "0.1.0"
            linux { iconFile.set(rootProject.file("../../app_icons/wdvx.png")) }
            windows { iconFile.set(rootProject.file("../../app_icons/wdvx.ico")) }
        }
    }
}

afterEvaluate {
    tasks.named<Jar>("packageUberJarForCurrentOS") {
        // Dependency signatures describe their original manifests, not the merged application JAR.
        exclude("META-INF/*.SF", "META-INF/*.RSA", "META-INF/*.DSA", "META-INF/*.EC")
        if (desktopTarget != null) archiveAppendix.set(desktopTarget)
    }
}
