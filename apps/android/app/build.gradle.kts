import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    namespace = "app.podlist"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    ndkVersion = "27.1.12297006"
    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
            version = "3.22.1"
        }
    }
    defaultConfig {
        applicationId = "app.podlist"
        minSdk = 34
        targetSdk = 37
        versionCode = providers.gradleProperty("podlistVersionCode").map {
            it.toInt().also { code -> require(code in 1..2_100_000_000) }
        }.getOrElse(1)
        versionName = "0.1.0"
        // Rust's CoreLibrary syncs, indexes and lists only in builds that ask for it, until
        // pod-ya2s.8 has qualified it. A build without it takes a Library it finds lent back.
        buildConfigField("boolean", "RUST_LIBRARY",
            (providers.gradleProperty("podlistRustLibrary").orNull == "true").toString())
        // Trim Silence and speed in the shared Rust renderer instead of PauseTrimmer and Sonic.
        // See docs/performance/android-shared-renderer.md.
        buildConfigField("boolean", "SHARED_RENDERER",
            (providers.gradleProperty("podlistSharedRenderer").orNull == "true").toString())
        // The regular runner clears storage at every launch. Cross-client phases
        // share one disposable install, which run.sh clears once before Connect.
        testInstrumentationRunner = if (providers.gradleProperty("podlistCrossClientSync").orNull == "true") {
            "androidx.test.runner.AndroidJUnitRunner"
        } else {
            "app.podlist.PodListTestRunner"
        }
    }
    // Keep physical testing separate from personal Libraries. Use the release
    // transport and local development signature, without instrumentation.
    buildTypes.create("dogfood") {
        initWith(buildTypes.getByName("release"))
        applicationIdSuffix = ".dogfood"
        versionNameSuffix = "-dogfood"
        signingConfig = signingConfigs.getByName("debug")
        matchingFallbacks.add("release")
    }
    sourceSets.getByName("dogfood").kotlin.directories.add("src/release/kotlin")
    sourceSets.getByName("androidTest").kotlin.directories.add("src/flowRun/kotlin")
    sourceSets.getByName("androidTest").kotlin.directories.add("../data/src/benchmark/kotlin")
    // The playback runner clears storage. Keep opt-in recording runs in a
    // separate install and never package the recording in the application.
    providers.gradleProperty("podlistPlaybackFixtures").orNull?.let { fixtures ->
        buildTypes.getByName("debug").applicationIdSuffix = ".playbacktest"
        sourceSets.getByName("androidTest").assets.directories.add(fixtures)
    }
    buildFeatures { compose = true; buildConfig = true }
    // Robolectric layout tests read the merged resources and the test activity's manifest.
    testOptions { unitTests.isIncludeAndroidResources = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
// Keep local debug and dogfood package IDs stable for upgrades and VM scripts.
androidComponents {
    onVariants(selector().withBuildType("release")) { variant ->
        variant.applicationId.set("com.podlist.app")
    }
}
kotlin {
    jvmToolchain(25)
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}
composeCompiler {
    stabilityConfigurationFiles.add(layout.projectDirectory.file("compose_compiler_config.conf"))
}
dependencies {
    implementation(project(":data"))
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    // Decode pairing invitations on-device, including on phones without Play services.
    implementation("androidx.camera:camera-camera2:1.7.0")
    implementation("androidx.camera:camera-view:1.7.0")
    implementation("androidx.camera:camera-lifecycle:1.7.0")
    implementation("com.google.zxing:core:3.6.0")
    implementation("androidx.media3:media3-exoplayer:1.11.2")
    implementation("androidx.media3:media3-session:1.11.2")
    implementation("androidx.work:work-runtime-ktx:2.12.0")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    // Shared navigation and list/detail layouts for phones, foldables and tablets.
    implementation("androidx.compose.material3:material3-adaptive-navigation-suite")
    implementation("androidx.compose.material3.adaptive:adaptive-layout")
    implementation("androidx.compose.material3.adaptive:adaptive-navigation")
    implementation("androidx.lifecycle:lifecycle-viewmodel-ktx:2.11.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("net.java.dev.jna:jna:5.19.1")
    // Phone, foldable and tablet layouts run on the JVM: Robolectric, Compose UI tests and fake folds.
    testImplementation(platform("androidx.compose:compose-bom:2026.12.00"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("org.robolectric:robolectric:4.18.1")
    testImplementation("androidx.window:window-testing:1.5.1")
    testImplementation("androidx.test.espresso:espresso-core:3.7.0")
    // The UI flow run (CRITIQUE.md § Flow run) is an instrumented test against the demo server.
    androidTestImplementation(platform("androidx.compose:compose-bom:2026.12.00"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test:core-ktx:1.7.0")
    androidTestImplementation("androidx.test.ext:junit-ktx:1.3.0")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.4.1")
    // Espresso before 3.7 calls InputManager.getInstance, which Android 16 removed.
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}

// JVM tests exercise the native detector and resume policy through production JNI.
val hostAudioDir = layout.buildDirectory.dir("host-audio")
val hostAudio = tasks.register<Exec>("hostAudio") {
    val root = rootProject.projectDir.parentFile.parentFile
    inputs.files(fileTree(root.resolve("packages/audio/src")), fileTree("src/main/cpp"),
        fileTree(root.resolve("packages/audio/jni")), fileTree(root.resolve("packages/audio/include")),
        root.resolve("apps/apple/Sources/PodListAudio/include/PodListAudio.h"), root.resolve("scripts/audio/build-jvm.sh"))
    outputs.dir(hostAudioDir)
    environment("JAVA_HOME", System.getProperty("java.home"))
    commandLine("sh", root.resolve("scripts/audio/build-jvm.sh"), hostAudioDir.get().asFile)
}
tasks.withType<Test>().configureEach {
    dependsOn(hostAudio)
    systemProperty("podlistRustLibrary", providers.gradleProperty("podlistRustLibrary").orElse("false").get())
    // These libraries and the optional recording comparisons live outside the test classpath.
    inputs.dir(hostAudioDir)
    inputs.dir(rootProject.file("build/core-host"))
    providers.environmentVariable("PODLIST_AUDIO_FIXTURES").orNull?.let { inputs.dir(it) }
    providers.environmentVariable("PODLIST_RENDER_FIXTURES").orNull?.let { recordings ->
        inputs.files(fileTree(recordings) { include("recording-*.wav") })
        // The private renders live outside Gradle's outputs. A cached test result
        // would leave a fresh comparison folder empty or reuse stale audio.
        if (providers.environmentVariable("PODLIST_RENDER_OUTPUT").isPresent) {
            outputs.upToDateWhen { false }
        }
    }
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    systemProperty("jna.library.path", rootProject.file("build/core-host").absolutePath)
    systemProperty("java.library.path", hostAudioDir.get().asFile.absolutePath + File.pathSeparator + System.getProperty("java.library.path"))
}
