import java.net.URI

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Set only in a disposable source patch made by scripts/independent_native.py.
data class IndependentBuild(
    val packageName: String, val scheme: String, val host: String,
    val mailbox: String, val models: String, val relay: String,
)
val independent: IndependentBuild? = null

// With no channel, keep the existing dual-variant CI and interop build.
fun setting(name: String) = (project.findProperty(name) as? String) ?: System.getenv(name)
val channel = setting("HF_CHANNEL")
require(channel in listOf(null, "development", "staging", "production")) {
    "HF_CHANNEL must be development, staging or production"
}
require(System.getenv("HF_CHANNEL") == null || channel == System.getenv("HF_CHANNEL")) {
    "Conflicting HF_CHANNEL settings"
}
require(independent == null || channel == null) { "Independent builds cannot select an official channel" }
val development = channel == "development"
val staging = channel == "staging"
val isolated = development || staging || independent != null
val appId = independent?.packageName ?: when (channel) {
    "development" -> "org.homefellow.app.dev"
    "staging" -> "org.homefellow.app.staging"
    else -> "org.homefellow.app"
}
val displayName = when (channel) {
    "development" -> "Homefellow Dev"
    "staging" -> "Homefellow Nightly"
    else -> "Homefellow"
}
val inviteScheme = independent?.scheme ?: when (channel) {
    "development" -> "homefellow-dev"
    "staging" -> "homefellow-staging"
    else -> "homefellow"
}
val inviteHost = independent?.host ?: if (isolated) "" else "homefellow.org"
val nearRelay = independent?.relay ?: if (isolated) "none" else ""
val buildLabel = if (independent != null) "independent" else when (channel) {
    "development" -> "dev"
    "staging" -> "staging"
    "production" -> ""
    else -> setting("HF_BUILD_LABEL").orEmpty().filter { it.isLetterOrDigit() || it == '.' || it == '-' }
}

val prodMailbox = "https://mailbox.homefellow.org"
val debugMailbox = independent?.mailbox ?: setting("HF_MAILBOX_ADDRESS").orEmpty()
val wakeRelay = if (staging) setting("HF_WAKE_RELAY").orEmpty() else ""
val modelBaseUrl = independent?.models ?: setting("HF_MODEL_BASE_URL") ?: "https://releases.homefellow.org/models"

// Only configured test origins. Reject aliases of the public services, credentials,
// paths and ambiguous authorities before interpolating an address into BuildConfig.
fun testOrigin(name: String, value: String) {
    val uri = runCatching { URI(value) }.getOrNull()
    require(uri != null && uri.host != null && uri.rawUserInfo == null &&
        uri.scheme in (if (development) listOf("http", "https") else listOf("https")) &&
        uri.host.lowercase().trimEnd('.') !in setOf(URI(prodMailbox).host, "wake.homefellow.org", "relay.homefellow.org") &&
        (uri.port == -1 || uri.port in 1..65535) && !uri.rawAuthority.endsWith(':') &&
        uri.rawPath.isEmpty() && uri.rawQuery == null && uri.rawFragment == null &&
        value.length <= 256 && value.all { it.code in 33..126 }) {
        "$name must be an explicit non-production origin without a trailing slash" +
            if (staging) " (HTTPS required)" else ""
    }
}
if (staging || (development && debugMailbox.isNotEmpty())) testOrigin("HF_MAILBOX_ADDRESS", debugMailbox)
if (staging) {
    testOrigin("HF_WAKE_RELAY", wakeRelay)
    require(!wakeRelay.equals(debugMailbox, ignoreCase = true)) { "Staging requires separate mailbox and wake services" }
}
if (channel == "production") {
    require(debugMailbox.isEmpty() || debugMailbox == prodMailbox) { "Unexpected production mailbox" }
    require(setting("HF_WAKE_RELAY").isNullOrEmpty()) { "Android production wake is disabled" }
}
require(listOf(debugMailbox, modelBaseUrl).none { it.any { c -> c == '"' || c == '\\' || c.isISOControl() } }) {
    "Invalid characters in a build URL"
}

// Version defaults (kept in sync with root VERSION by scripts/check-contracts.sh & scripts/bump-version.sh).
val defaultVersionName = "0.1.0"
val appVersionName = (project.findProperty("HF_VERSION_NAME") as? String)?.takeIf { it.isNotBlank() }
    ?: System.getenv("HF_VERSION_NAME")?.takeIf { it.isNotBlank() }
    ?: defaultVersionName
val rawVersionCode = (project.findProperty("HF_VERSION_CODE") as? String)?.takeIf { it.isNotBlank() }
    ?: System.getenv("HF_VERSION_CODE")?.takeIf { it.isNotBlank() }
val appVersionCode = rawVersionCode?.let { raw ->
    raw.toIntOrNull()?.takeIf { it > 0 }
        ?: throw GradleException("HF_VERSION_CODE must be a positive integer, got '$raw'")
} ?: 1

// Never inherit release credentials in a test package. CI may leave either Release unsigned.
val signingPrefix = if (staging) "HF_ANDROID_STAGING_" else "HF_ANDROID_"
fun signingValue(suffix: String) = setting(signingPrefix + suffix)?.takeIf { it.isNotBlank() }
val releaseKeystorePath = if (development || independent != null) null else signingValue("KEYSTORE")
if (staging && releaseKeystorePath != null) {
    val productionKey = setting("HF_ANDROID_KEYSTORE")?.takeIf { it.isNotBlank() }
    require(productionKey == null || file(productionKey).canonicalFile != file(releaseKeystorePath).canonicalFile) {
        "Use a separate keystore for staging"
    }
}

// The asset root also contains Python tooling, build inputs and documentation.
// Only the catalogs opened by the app and the display assets go in its APK.
val runtimeAssetDir = "build/generated/runtime-assets"
val runtimeAssets = tasks.register<Sync>("runtimeAssets") {
    from(rootProject.file("../../assets")) {
        include("faces/*.jpg", "faces/avatars.json", "paintings/*.jpg", "fonts/*.ttf", "fonts/OFL-*.txt")
        include("lists/brands.json", "lists/vehicles.json", "lists/providers.json",
            "lists/models.json", "lists/voice_models.json")
    }
    into(runtimeAssetDir)
}
tasks.named("preBuild").configure { dependsOn(runtimeAssets) }

android {
    namespace = "org.homefellow.app"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = appId
        resValue("string", "app_name", displayName)
        // Keep the crane and change the sky on both legacy and adaptive icons.
        resValue("color", "launcher_sky", if (development) "#00675B" else if (staging) "#723390" else "#1A2150")
        resValue("color", "launcher_top", if (development) "#008374" else if (staging) "#893FB3" else "#232F6B")
        resValue("color", "launcher_bottom", if (development) "#00443F" else if (staging) "#491B67" else "#121A3F")
        manifestPlaceholders["inviteScheme"] = inviteScheme
        manifestPlaceholders["inviteHost"] = inviteHost
        buildConfigField("String", "INVITE_HOST", "\"$inviteHost\"")
        buildConfigField("String", "NEAR_RELAY", "\"$nearRelay\"")
        buildConfigField("String", "INVITE_SCHEME", "\"$inviteScheme\"")
        buildConfigField("boolean", "ISOLATED", isolated.toString())
        buildConfigField("String", "WAKE_RELAY", "\"$wakeRelay\"")
        // Android 6 in code, so picture frames stay possible; Android 11 and later is what's promised.
        minSdk = 23
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersionName
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        buildConfigField("String", "MODEL_BASE_URL", "\"$modelBaseUrl\"")
        // About's "Version 0.1.0 (staging)": a build's label, baked in by whoever builds it (none by default).
        buildConfigField("String", "BUILD_LABEL", "\"$buildLabel\"")
    }

    if (releaseKeystorePath != null) {
        signingConfigs {
            create("release") {
                storeFile = file(releaseKeystorePath)
                storePassword = signingValue("KEYSTORE_PASSWORD")
                    ?: throw GradleException("${signingPrefix}KEYSTORE_PASSWORD must be set.")
                keyAlias = signingValue("KEY_ALIAS")
                    ?: throw GradleException("${signingPrefix}KEY_ALIAS must be set.")
                keyPassword = signingValue("KEY_PASSWORD") ?: storePassword
            }
        }
    }

    buildTypes {
        debug {
            // A mailbox on this machine over plain HTTP, for the instrumented tests.
            val httpsOnly = development && !debugMailbox.startsWith("http://")
            buildConfigField("boolean", "HTTPS_ONLY", httpsOnly.toString())
            buildConfigField("String", "MAILBOX", "\"$debugMailbox\"")
            ndk {
                // arm64 and 32-bit arm for tablets and frames; x86_64 for the emulator.
                abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
            }
        }
        release {
            if (releaseKeystorePath != null) {
                signingConfig = signingConfigs.getByName("release")
            }
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            buildConfigField("boolean", "HTTPS_ONLY", "true")
            val mailbox = independent?.mailbox ?: if (staging) debugMailbox else prodMailbox
            buildConfigField("String", "MAILBOX", "\"$mailbox\"")
            ndk {
                // Production phones, tablets, and frames are ARM; omit x86_64 from release APKs.
                abiFilters += listOf("arm64-v8a", "armeabi-v7a")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        // java.time on Android 6 and 7.
        isCoreLibraryDesugaringEnabled = true
    }

    buildFeatures {
        compose = true
        buildConfig = true
        resValues = true
    }

    // The core's Kotlin bindings, made by scripts/build-core.sh.
    sourceSets {
        getByName("test").resources.directories += "../../../crates/ffi/tests/fixtures"
        getByName("androidTest").assets.directories += "../../../crates/ffi/tests/fixtures"
        getByName("main") {
            kotlin.directories += "build/generated/uniffi"
            assets.directories += runtimeAssetDir
        }
    }

    packaging {
        jniLibs {
            // Stored uncompressed and page-aligned, loaded straight from the APK.
            useLegacyPackaging = false
        }
    }
}

androidComponents {
    beforeVariants { variant ->
        if (channel != null || independent != null) variant.enable = variant.buildType == (if (development) "debug" else "release")
    }
    onVariants { variant ->
        if (inviteHost.isNotEmpty()) variant.sources.manifests.addStaticManifestFile("src/publicLinks/AndroidManifest.xml")
    }
}

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.5")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    // Material's adaptive panes (a list beside its item, a supporting pane) and their back navigation.
    implementation("androidx.compose.material3.adaptive:adaptive:1.3.0")
    implementation("androidx.compose.material3.adaptive:adaptive-layout:1.3.0")
    implementation("androidx.compose.material3.adaptive:adaptive-navigation:1.3.0")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-splashscreen:1.2.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.0")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // UniFFI's Kotlin calls Rust through JNA. 5.17 or later: older builds crash on 16 KB-page devices.
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    // Live QR & VIN barcode scanning with zero Google Play Services dependency (works on Fire OS & tablets too).
    implementation("androidx.camera:camera-core:1.4.2")
    implementation("androidx.camera:camera-camera2:1.4.2")
    implementation("androidx.camera:camera-lifecycle:1.4.2")
    implementation("androidx.camera:camera-view:1.4.2")
    implementation("com.google.zxing:core:3.6.0")
    // Bundled on-device OCR for VIN text and appliance labels (runs 100% locally, no Play Services required).
    implementation("com.google.mlkit:text-recognition:16.0.1")
    // Biometric unlock for sensitive fields and recovery words.
    implementation("androidx.biometric:biometric:1.4.0")
    // Local reminders and scheduled notifications.
    implementation("androidx.work:work-runtime-ktx:2.12.0")
    // Live mailbox WebSocket watch (`GET /v1/watch`) with zero Play Services dependency (API 23+ & Fire OS).
    implementation("com.squareup.okhttp3:okhttp:4.12.0")

    testImplementation("junit:junit:4.13.2")
    // Android's own org.json is a stub on the JVM.
    testImplementation("org.json:json:20250517")

    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test:core:1.7.0")
}

// JVM tests read the shared catalogs directly, outside the Gradle test classpath.
tasks.withType<Test>().configureEach {
    inputs.files(fileTree(rootProject.file("../../assets/lists")) { include("*.json") })
}

// The core for Android and its bindings (scripts/build-core.sh), rerun when the Rust changes. `-PskipCore` uses
// what's already built. Pure JVM unit tests (`testDebugUnitTest`) don't need native .so libs when generated UniFFI
// Kotlin bindings are already present, so coreLibs is wired to JNI packaging tasks (and to Kotlin compile only when
// the generated bindings are missing).
val coreLibs = tasks.register<Exec>("coreLibs") {
    val root = rootProject.projectDir
    workingDir = root
    commandLine("sh", "scripts/build-core.sh")
    listOf("protocol", "core", "commands", "mailbox-client", "near", "voice", "ffi").forEach {
        inputs.dir(root.resolve("../../crates/$it/src"))
        inputs.file(root.resolve("../../crates/$it/Cargo.toml"))
    }
    inputs.file(root.resolve("scripts/build-core.sh"))
    inputs.file(root.resolve("../../scripts/build_paths.py"))
    inputs.file(root.resolve("../../crates/ffi/generate-bindings.sh"))
    inputs.files(fileTree(root.resolve("../../assets/lists")) { include("*.json") })
    inputs.property("localVoice", providers.environmentVariable("HOMEFELLOW_VOICE_LOCAL").orElse("0"))
    inputs.file(root.resolve("../../Cargo.toml"))
    inputs.file(root.resolve("../../Cargo.lock"))
    inputs.dir(root.resolve("../../vendor/oi-kit-local-inference"))
    inputs.property("abis", System.getenv("HOMEFELLOW_ANDROID_ABIS") ?: "all")
    outputs.dir(projectDir.resolve("src/main/jniLibs"))
    outputs.dir(projectDir.resolve("build/generated/uniffi"))
    onlyIf { !project.hasProperty("skipCore") }
}
val uniffiBindingsDir = projectDir.resolve("build/generated/uniffi")
tasks.configureEach {
    when (name) {
        "mergeDebugJniLibFolders", "mergeReleaseJniLibFolders" -> dependsOn(coreLibs)
        "compileDebugKotlin", "compileReleaseKotlin" -> {
            val hasBindings = uniffiBindingsDir.walkTopDown().any { it.isFile && it.extension == "kt" }
            if (!hasBindings) {
                dependsOn(coreLibs)
            }
        }
    }
    // Whatever reads the bindings (compiling, lint) runs after coreLibs whenever coreLibs runs in the same build,
    // so it never reads them while they're rewritten (Gradle refuses an implicit dependency otherwise).
    if (name.startsWith("compile") || name.startsWith("lint") || name.startsWith("generate")) {
        mustRunAfter(coreLibs)
    }
}
