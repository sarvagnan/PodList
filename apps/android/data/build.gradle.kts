import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins { `java-library`; kotlin("jvm"); kotlin("plugin.serialization") }
kotlin {
    sourceSets.test { kotlin.srcDir("src/benchmark/kotlin") }
    jvmToolchain(25)
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}
java { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
dependencies {
    api(project(":domain"))
    compileOnly("net.java.dev.jna:jna:5.19.1")
    testImplementation("net.java.dev.jna:jna:5.19.1")
    testImplementation(kotlin("test-junit5"))
    testImplementation(platform("org.junit:junit-bom:6.1.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}
tasks.test {
    useJUnitPlatform()
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    systemProperty("jna.library.path", rootProject.file("build/core-host").absolutePath)
    systemProperty("podlist.protocol", rootProject.file("../../packages/domain/protocol").absolutePath)
    systemProperty("podlist.repo", rootProject.file("../..").absolutePath)
    System.getProperty("podlist.bench.full")?.let { systemProperty("podlist.bench.full", it) }
    inputs.dir(rootProject.file("../../packages/domain/protocol"))
    // JNA and the contract tests read these outside the JVM classpath.
    inputs.dir(rootProject.file("build/core-host"))
    inputs.file(rootProject.file("../../packages/core/tests/fixtures/playback-contract.json"))
    inputs.files(rootProject.file("../../packages/domain/src/Sql.ts"), rootProject.file("../../packages/web/src/platform/LocalDb.ts"))
    inputs.files(rootProject.file("app/src/main/res/values/strings.xml"), rootProject.file("app/src/main/kotlin/app/podlist/MainActivity.kt"), rootProject.file("../../packages/web/ui-flows/demo.mjs"))
    testLogging { events("passed", "skipped", "failed") }
}
