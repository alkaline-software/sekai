// build.gradle.kts for :app of Tidepool, a fictional music player.
// Gradle Kotlin DSL: plugins, version catalogs, typed extensions, custom
// tasks with inputs and outputs, and configuration avoidance.

import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.tasks.KotlinCompile
import java.io.ByteArrayOutputStream
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.serialization)
    id("com.google.devtools.ksp") version "2.1.0-1.0.29"
    `maven-publish`
}

/* Values read once at configuration time. Keep this block cheap: it runs on
   every Gradle invocation, even `./gradlew help`. */
val gitSha: Provider<String> = providers.exec {
    commandLine("git", "rev-parse", "--short=10", "HEAD")
    isIgnoreExitValue = true
}.standardOutput.asText.map { it.trim().ifEmpty { "unknown" } }

val buildStamp: String = DateTimeFormatter.ofPattern("yyyyMMdd.HHmm").withZone(ZoneOffset.UTC).format(Instant.now())
val isCi = providers.environmentVariable("CI").map(String::toBoolean).getOrElse(false)
val versionMajor = 3
val versionMinor = 8
val versionPatch = 1

android {
    namespace = "app.tidepool"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.tidepool.player"
        minSdk = 26
        targetSdk = 35
        versionCode = versionMajor * 10_000 + versionMinor * 100 + versionPatch
        versionName = "$versionMajor.$versionMinor.$versionPatch"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        buildConfigField("String", "GIT_SHA", "\"${gitSha.get()}\"")
        buildConfigField("String", "BUILD_STAMP", "\"$buildStamp\"")
        resourceConfigurations += listOf("en", "zh-rCN", "zh-rTW", "ja", "ko", "fr", "de", "es", "ar", "iw")

        ndk { abiFilters += setOf("arm64-v8a", "x86_64") }
    }

    signingConfigs {
        create("release") {
            storeFile = file(providers.gradleProperty("tidepool.keystore").getOrElse("release.jks"))
            storePassword = System.getenv("TIDEPOOL_STORE_PASSWORD") ?: ""
            keyAlias = "tidepool"
            keyPassword = System.getenv("TIDEPOOL_KEY_PASSWORD") ?: ""
        }
    }

    buildTypes {
        getByName("debug") {
            applicationIdSuffix = ".debug"
            isDebuggable = true
            manifestPlaceholders["appLabel"] = "Tidepool β"
        }
        getByName("release") {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("release")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            manifestPlaceholders["appLabel"] = "Tidepool"
        }
        register("benchmark") {
            initWith(getByName("release"))
            matchingFallbacks += listOf("release")
            isDebuggable = false
        }
    }

    flavorDimensions += "store"
    productFlavors {
        create("play") { dimension = "store" }
        create("china") {
            dimension = "store"
            applicationIdSuffix = ".cn"
            manifestPlaceholders["appLabel"] = "潮池音乐"
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        isCoreLibraryDesugaringEnabled = true
    }

    packaging {
        resources.excludes += setOf("/META-INF/{AL2.0,LGPL2.1}", "META-INF/*.kotlin_module", "**/*.md")
    }

    testOptions {
        unitTests.all { test ->
            test.maxHeapSize = "2g"
            test.systemProperty("tidepool.locale", "ja-JP")
            test.jvmArgs("-Dfile.encoding=UTF-8", "-XX:+UseParallelGC")
        }
    }
}

tasks.withType<KotlinCompile>().configureEach {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
        allWarningsAsErrors.set(isCi)
        freeCompilerArgs.addAll("-opt-in=kotlin.RequiresOptIn", "-Xcontext-receivers", "-Xjsr305=strict")
    }
}

ksp {
    arg("room.schemaLocation", "$projectDir/schemas")
    arg("room.incremental", "true")
}

dependencies {
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.bundles.compose)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.kotlinx.serialization.json)
    implementation("androidx.room:room-runtime:2.6.1")
    implementation("androidx.room:room-ktx:2.6.1")
    ksp("androidx.room:room-compiler:2.6.1")
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.3")

    "chinaImplementation"("com.example.payments:wallet-cn:1.4.0") {
        exclude(group = "com.google.android.gms")
        because("Play services are not available on that store")
    }

    testImplementation(kotlin("test"))
    testImplementation(libs.kotlinx.coroutines.test)
    androidTestImplementation("androidx.test.ext:junit:1.2.1")

    constraints {
        implementation("com.squareup.okio:okio:3.9.1") { because("CVE fix in transitive dependency") }
    }
}

// ---- a custom task with declared inputs and outputs ------------------------

abstract class GenerateLicensesTask : DefaultTask() {
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val licenseFiles: ConfigurableFileCollection

    @get:Input
    abstract val header: Property<String>

    @get:OutputFile
    abstract val output: RegularFileProperty

    @TaskAction
    fun run() {
        val body = licenseFiles.files.sortedBy { it.name }.joinToString("\n\n") { f -> "## ${f.nameWithoutExtension}\n\n${f.readText().trim()}" }
        output.get().asFile.writeText("${header.get()}\n\n$body\n")
        logger.lifecycle("Wrote ${licenseFiles.files.size} licenses to ${output.get().asFile.relativeTo(project.rootDir)}")
    }
}

val generateLicenses by tasks.registering(GenerateLicensesTask::class) {
    group = "documentation"
    description = "Collects third-party licenses into one Markdown file."
    licenseFiles.from(fileTree("licenses") { include("**/*.txt") })
    header.set("""
        # Open-source licenses
        Tidepool ${android.defaultConfig.versionName} (build $buildStamp, ${gitSha.get()})
        オープンソースライセンス · 오픈 소스 라이선스 · 开源许可
    """.trimIndent())
    output.set(layout.buildDirectory.file("generated/licenses/LICENSES.md"))
}

tasks.named("preBuild") { dependsOn(generateLicenses) }

tasks.register<Exec>("printApkSize") {
    dependsOn("assemblePlayRelease")
    val out = ByteArrayOutputStream()
    standardOutput = out
    commandLine("sh", "-c", "du -h build/outputs/apk/play/release/*.apk | awk '{ print \$1 \"\\t\" \$2 }'")
    doLast { println("APK size: ${out.toString(Charsets.UTF_8).trim()}") }
}

publishing {
    publications {
        register<MavenPublication>("release") {
            groupId = "app.tidepool"
            artifactId = "player"
            version = android.defaultConfig.versionName
            pom { description.set("A long description line for the published artifact, the kind that ends up in Maven Central's search results and has to survive copy and paste from a README without being wrapped: Tidepool plays local and streamed music with gapless playback, ReplayGain, lyrics in 日本語, 한국어 and 中文, and a car mode.") }
        }
    }
}
