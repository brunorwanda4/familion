import java.io.File
import java.util.Properties

plugins {
    id("com.android.application")
}

val repoRoot: File = rootProject.projectDir.parentFile.parentFile.parentFile

fun resolveBuildNumber(): Int {
    val fromEnv = System.getenv("FAMILION_BUILD_NUMBER")
        ?: System.getenv("UMURYANGO_BUILD_NUMBER")
    fromEnv?.trim()?.toIntOrNull()?.takeIf { it > 0 }?.let { return it }

    val buildFile = File(repoRoot, ".build_number")
    if (buildFile.isFile) {
        buildFile.readText().trim().toIntOrNull()?.takeIf { it > 0 }?.let { return it }
    }
    return 1
}

fun resolveVersionName(): String {
    val cargoToml = File(repoRoot, "Cargo.toml")
    if (cargoToml.isFile) {
        val regex = Regex("""^version\s*=\s*"([^"]+)"""")
        for (line in cargoToml.readLines()) {
            val match = regex.find(line.trim())
            if (match != null) {
                return match.groupValues[1].trim()
            }
        }
    }
    return "0.1.1"
}

val keystorePropertiesFile = rootProject.file("keystore.properties").let { localFile ->
    if (localFile.isFile) localFile else File(repoRoot, "android/keystore/keystore.properties")
}
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.isFile) {
        keystorePropertiesFile.inputStream().use(::load)
    }
}

fun signingValue(property: String, environment: String): String? =
    keystoreProperties.getProperty(property)?.takeIf(String::isNotBlank)
        ?: System.getenv(environment)?.takeIf(String::isNotBlank)

val configuredStoreFile = signingValue("storeFile", "ANDROID_KEYSTORE_PATH")?.let { path ->
    File(path).let { file ->
        if (file.isAbsolute) file else keystorePropertiesFile.parentFile.resolve(file)
    }
}
val configuredStorePassword = signingValue("storePassword", "ANDROID_KEYSTORE_PASSWORD")
val configuredKeyAlias = signingValue("keyAlias", "ANDROID_KEY_ALIAS")
val configuredKeyPassword = signingValue("keyPassword", "ANDROID_KEY_PASSWORD")
val releaseSigningConfigured = configuredStoreFile?.isFile == true &&
    configuredStorePassword != null && configuredKeyAlias != null && configuredKeyPassword != null
val allowDebugSigning = providers.gradleProperty("allowDebugSigning").orNull == "true"

gradle.taskGraph.whenReady {
    val buildsRelease = allTasks.any { task -> task.name.contains("Release", ignoreCase = true) }
    if (buildsRelease && !releaseSigningConfigured && !allowDebugSigning) {
        throw GradleException(
            "Release signing is not configured. Add crates/mobile/android/keystore.properties " +
                "(or android/keystore/keystore.properties) or set ANDROID_KEYSTORE_* environment variables. " +
                "For local testing only, pass -PallowDebugSigning=true."
        )
    }
}

android {
    namespace = "rw.umuryango.app"
    compileSdk = 34

    defaultConfig {
        applicationId = "rw.umuryango.app"
        minSdk = 26
        targetSdk = 34
        versionCode = resolveBuildNumber()
        versionName = resolveVersionName()

        ndk {
            abiFilters += listOf("arm64-v8a")
        }

        manifestPlaceholders["nativeLibraryName"] = "umuryango_mobile"
    }

    flavorDimensions += "distribution"
    productFlavors {
        create("sideload") {
            dimension = "distribution"
        }
        create("play") {
            dimension = "distribution"
        }
    }

    signingConfigs {
        getByName("debug") {
            enableV2Signing = true
            enableV3Signing = true
        }
        create("release") {
            if (releaseSigningConfigured) {
                storeFile = configuredStoreFile
                storePassword = configuredStorePassword
                keyAlias = configuredKeyAlias
                keyPassword = configuredKeyPassword
            }
            enableV2Signing = true
            enableV3Signing = true
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(
                if (releaseSigningConfigured) "release" else "debug"
            )
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
        debug {
            isDebuggable = true
            isJniDebuggable = true
        }
    }

    externalNativeBuild {
        // Native .so libraries are compiled externally via cargo-ndk into src/main/jniLibs.
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }
}

dependencies {
    implementation("androidx.activity:activity:1.9.3")
    implementation("androidx.core:core:1.12.0")
    implementation("androidx.core:core-splashscreen:1.0.1")
    implementation("androidx.credentials:credentials:1.3.0")
    implementation("androidx.credentials:credentials-play-services-auth:1.3.0")
    implementation("com.google.android.libraries.identity.googleid:googleid:1.1.1")
    implementation("com.google.firebase:firebase-messaging:24.1.0")
}

if (file("google-services.json").exists()) {
    apply(plugin = "com.google.gms.google-services")
}
