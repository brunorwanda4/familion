buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.1.0")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:1.9.22")
    }
}

tasks.register("clean", Delete::class) {
    delete(rootProject.layout.buildDirectory)
}

tasks.register<Exec>("buildRustRelease") {
    group = "rust"
    description = "Compile the Familion Rust native library for arm64-v8a using cargo-ndk."
    workingDir = rootProject.projectDir.parentFile.parentFile.parentFile
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "-o", "crates/mobile/android/app/src/main/jniLibs",
        "--platform", "26",
        "build", "--release", "-p", "umuryango-mobile"
    )
}

tasks.register<Exec>("buildRustDebug") {
    group = "rust"
    description = "Compile the Familion Rust native library for arm64-v8a (debug) using cargo-ndk."
    workingDir = rootProject.projectDir.parentFile.parentFile.parentFile
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "-o", "crates/mobile/android/app/src/main/jniLibs",
        "--platform", "26",
        "build", "-p", "umuryango-mobile"
    )
}
