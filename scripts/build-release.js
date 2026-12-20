#!/usr/bin/env bun
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { spawnSync } from "node:child_process";
import os from "node:os";
import path from "node:path";

function parseCliArgs(argv) {
  let targetArg = "all";
  let hasTarget = false;
  let shouldInstall = false;
  let buildAab = false;
  let showHelp = false;
  let envFile = "";

  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token === "-h" || token === "--help") {
      showHelp = true;
    } else if (token === "--install") {
      shouldInstall = true;
    } else if (token === "--aab") {
      buildAab = true;
    } else if (token.startsWith("--env-file=")) {
      envFile = token.slice("--env-file=".length).trim();
    } else if (token === "--env-file") {
      const next = argv[i + 1];
      if (!next || next.startsWith("-")) {
        console.error("Missing path after --env-file");
        process.exit(1);
      }
      envFile = next.trim();
      i += 1;
    } else if (!token.startsWith("-") && !hasTarget) {
      targetArg = token.toLowerCase();
      hasTarget = true;
    }
  }

  return { targetArg, shouldInstall, buildAab, showHelp, envFile };
}

const cli = parseCliArgs(process.argv.slice(2));

if (cli.showHelp) {
  console.log(`
Familion Cross-Platform Release Builder (Windows & Android)

Usage:
  bun run build:all                  Build both Windows (.exe) and Android (.apk) into dist/
  bun run build:windows              Build Windows desktop executable into dist/
  bun run build:android              Build Android arm64 APK into dist/
  bun run build:android -- --install Build Android APK and install/launch on connected USB device
  bun run build:android -- --aab     Build Android App Bundle (.aab) for Google Play

Environment:
  Automatically loads client build settings (such as PUBLIC_BASE_URL -> FAMILION_API_URL)
  from .env.production when present, ignoring local .env overrides and without embedding
  backend secrets into client binaries.
  Override the env file path with --env-file <path> or FAMILION_ENV_FILE=<path>.
`);
  process.exit(0);
}

const rootDir = process.cwd();
const distDir = path.join(rootDir, "dist");
mkdirSync(distDir, { recursive: true });

const BACKEND_OR_LOCAL_DEV_KEYS = [
  "DATABASE_URL",
  "DATABASE_MAX_CONNECTIONS",
  "JWT_SECRET",
  "JWT_EXPIRATION_HOURS",
  "ADMIN_SECRET",
  "RELEASE_TOKEN",
  "RELEASES_ARTIFACTS_DIR",
  "PUBLIC_WEB_URL",
  "PUBLIC_BASE_URL",
  "API_URL",
  "NEXT_PUBLIC_API_URL",
  "NEXT_PUBLIC_WS_URL",
  "NEXT_PUBLIC_DEFAULT_LOCALE",
  "PORT",
  "HOST",
  "RUST_LOG",
  "DEFAULT_LOCALE",
  "GOOGLE_CLIENT_ID",
  "GOOGLE_CLIENT_SECRET",
  "GOOGLE_REDIRECT_URI",
  "S3_ENDPOINT",
  "S3_ACCESS_KEY",
  "S3_SECRET_KEY",
  "S3_BUCKET",
  "S3_REGION",
];

function parseEnvValue(raw) {
  const trimmed = raw.trim();
  if (!trimmed) return "";
  const quote = trimmed[0];
  if ((quote === '"' || quote === "'") && trimmed.endsWith(quote) && trimmed.length >= 2) {
    const inner = trimmed.slice(1, -1);
    if (quote === '"') {
      return inner.replace(/\\"/g, '"').replace(/\\n/g, "\n").replace(/\\\\/g, "\\");
    }
    return inner;
  }
  return trimmed.replace(/\s+#.*$/, "").trim();
}

function parseEnvFile(filePath) {
  const vars = {};
  const content = readFileSync(filePath, "utf8");
  for (const rawLine of content.split(/\r?\n/)) {
    let line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    if (line.startsWith("export ")) {
      line = line.slice("export ".length).trim();
    }
    const eqIdx = line.indexOf("=");
    if (eqIdx <= 0) continue;
    const key = line.slice(0, eqIdx).trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) continue;
    vars[key] = parseEnvValue(line.slice(eqIdx + 1));
  }
  return vars;
}

function nonEmpty(value) {
  const trimmed = typeof value === "string" ? value.trim() : "";
  return trimmed.length > 0 ? trimmed : "";
}

function normalizeApiUrl(raw) {
  const trimmed = nonEmpty(raw).replace(/\/+$/, "");
  if (!trimmed) return "";
  return trimmed.replace(/\/api\/v1$/i, "").replace(/\/+$/, "");
}

function resolveReleaseBuildConfig() {
  // Bun auto-loads `.env` into `process.env` before scripts execute. Detect those
  // local-dev entries so `.env.production` always takes precedence for release builds.
  const dotEnvPath = path.join(rootDir, ".env");
  const dotEnvVars = existsSync(dotEnvPath) ? parseEnvFile(dotEnvPath) : {};

  function explicitShellEnv(key) {
    const val = nonEmpty(process.env[key]);
    if (!val) return "";
    if (Object.hasOwn(dotEnvVars, key) && dotEnvVars[key].trim() === val) {
      return "";
    }
    return val;
  }

  const explicitPath = cli.envFile || explicitShellEnv("FAMILION_ENV_FILE");
  let loadedEnvPath = "";
  let envFileVars = {};

  if (explicitPath) {
    const absPath = path.resolve(rootDir, explicitPath);
    if (!existsSync(absPath)) {
      console.error(`Requested env file does not exist: ${absPath}`);
      process.exit(1);
    }
    loadedEnvPath = absPath;
    envFileVars = parseEnvFile(absPath);
  } else {
    const defaultProdEnv = path.join(rootDir, ".env.production");
    if (existsSync(defaultProdEnv)) {
      loadedEnvPath = defaultProdEnv;
      envFileVars = parseEnvFile(defaultProdEnv);
    }
  }

  const cargoEnv = { ...process.env };
  for (const key of BACKEND_OR_LOCAL_DEV_KEYS) {
    delete cargoEnv[key];
  }

  const resolvedApiUrl = normalizeApiUrl(
    explicitShellEnv("FAMILION_API_URL") ||
      explicitShellEnv("UMURYANGO_API_URL") ||
      explicitShellEnv("API_URL") ||
      explicitShellEnv("NEXT_PUBLIC_API_URL") ||
      explicitShellEnv("PUBLIC_BASE_URL") ||
      nonEmpty(envFileVars.FAMILION_API_URL) ||
      nonEmpty(envFileVars.UMURYANGO_API_URL) ||
      nonEmpty(envFileVars.API_URL) ||
      nonEmpty(envFileVars.NEXT_PUBLIC_API_URL) ||
      nonEmpty(envFileVars.PUBLIC_BASE_URL),
  );

  if (resolvedApiUrl) {
    cargoEnv.FAMILION_API_URL = resolvedApiUrl;
    cargoEnv.UMURYANGO_API_URL = resolvedApiUrl;
  } else {
    delete cargoEnv.FAMILION_API_URL;
    delete cargoEnv.UMURYANGO_API_URL;
  }

  const resolvedGoogleWebClientId =
    explicitShellEnv("GOOGLE_WEB_CLIENT_ID") ||
    explicitShellEnv("FAMILION_GOOGLE_WEB_CLIENT_ID") ||
    explicitShellEnv("GOOGLE_CLIENT_ID") ||
    nonEmpty(envFileVars.GOOGLE_WEB_CLIENT_ID) ||
    nonEmpty(envFileVars.FAMILION_GOOGLE_WEB_CLIENT_ID) ||
    nonEmpty(envFileVars.GOOGLE_CLIENT_ID);

  if (resolvedGoogleWebClientId) {
    cargoEnv.GOOGLE_WEB_CLIENT_ID = resolvedGoogleWebClientId;
    cargoEnv.FAMILION_GOOGLE_WEB_CLIENT_ID = resolvedGoogleWebClientId;
  } else {
    delete cargoEnv.GOOGLE_WEB_CLIENT_ID;
    delete cargoEnv.FAMILION_GOOGLE_WEB_CLIENT_ID;
  }

  for (const key of [
    "FAMILION_RELEASE_MANIFEST_URL",
    "FAMILION_BUILD_NUMBER",
    "UMURYANGO_BUILD_NUMBER",
  ]) {
    const shellVal = explicitShellEnv(key);
    const prodVal = nonEmpty(envFileVars[key]);
    if (shellVal) {
      cargoEnv[key] = shellVal;
    } else if (prodVal) {
      cargoEnv[key] = prodVal;
    } else if (Object.hasOwn(dotEnvVars, key)) {
      delete cargoEnv[key];
    }
  }

  const androidSigningOverrides = {};
  for (const key of [
    "ANDROID_KEYSTORE_PATH",
    "ANDROID_KEYSTORE_PASSWORD",
    "ANDROID_KEY_ALIAS",
    "ANDROID_KEY_PASSWORD",
  ]) {
    const shellVal = explicitShellEnv(key);
    const prodVal = nonEmpty(envFileVars[key]);
    if (!shellVal && prodVal) {
      androidSigningOverrides[key] = prodVal;
    }
  }

  const displayEnv = loadedEnvPath
    ? path.relative(rootDir, loadedEnvPath) || path.basename(loadedEnvPath)
    : "(none; using shell environment)";
  console.log(`  Env file:         ${displayEnv}`);
  if (resolvedApiUrl) {
    console.log(`  FAMILION_API_URL: ${resolvedApiUrl}`);
  } else {
    console.warn(
      "  WARNING: No API URL configured (set PUBLIC_BASE_URL in .env.production or FAMILION_API_URL); app will default to http://127.0.0.1:4433",
    );
  }
  if (resolvedGoogleWebClientId) {
    console.log("  GOOGLE_WEB_CLIENT_ID: (configured)");
  }

  return { cargoEnv, androidSigningOverrides };
}

function writeSha256(filePath) {
  const bytes = readFileSync(filePath);
  const hash = createHash("sha256").update(bytes).digest("hex");
  const fileName = path.basename(filePath);
  const shaPath = `${filePath}.sha256`;
  writeFileSync(shaPath, `${hash}  ${fileName}\n`, "utf8");
  return { hash, shaPath };
}

function runCommand(cmd, cmdArgs, options = {}) {
  console.log(`\n==> Running: ${cmd} ${cmdArgs.join(" ")}`);
  const res = spawnSync(cmd, cmdArgs, {
    stdio: "inherit",
    cwd: options.cwd || rootDir,
    env: options.env || process.env,
    shell: process.platform === "win32" && cmd.endsWith(".bat"),
  });
  if (res.status !== 0) {
    console.error(`Command failed with exit code ${res.status ?? 1}: ${cmd} ${cmdArgs.join(" ")}`);
    process.exit(res.status ?? 1);
  }
}

function buildWindows(buildConfig) {
  console.log("\n====================================================");
  console.log("  Building Familion for Windows (x86_64)");
  console.log("====================================================");

  runCommand("cargo", ["build", "--release", "-p", "umuryango-app", "--bin", "familion"], {
    env: buildConfig.cargoEnv,
  });

  const targetRoot = process.env.CARGO_TARGET_DIR
    ? path.resolve(rootDir, process.env.CARGO_TARGET_DIR)
    : path.join(rootDir, "target");
  const exeExt = process.platform === "win32" ? ".exe" : "";
  const sourceBin = path.join(targetRoot, "release", `familion${exeExt}`);
  if (!existsSync(sourceBin)) {
    console.error(`Expected compiled binary not found at: ${sourceBin}`);
    process.exit(1);
  }

  const outBin = path.join(
    distDir,
    process.platform === "win32"
      ? "familion-windows-x86_64.exe"
      : `familion-${process.platform}-${process.arch}`,
  );
  copyFileSync(sourceBin, outBin);
  const { hash, shaPath } = writeSha256(outBin);

  console.log(`\n[Windows Build Complete]`);
  console.log(`  Binary: ${outBin}`);
  console.log(`  SHA256: ${hash} (${shaPath})`);
}

function syncAndroidLauncherIcons(androidDir) {
  const resDir = path.join(androidDir, "app", "src", "main", "res");
  const densities = ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"];

  for (const density of densities) {
    const srcIcon = path.join(
      rootDir,
      "crates",
      "app-gpui",
      "assets",
      "mobile",
      `mipmap-${density}`,
      "ic_launcher.png",
    );
    if (!existsSync(srcIcon)) continue;

    const dstDir = path.join(resDir, `mipmap-${density}`);
    mkdirSync(dstDir, { recursive: true });
    copyFileSync(srcIcon, path.join(dstDir, "ic_launcher.png"));
    copyFileSync(srcIcon, path.join(dstDir, "ic_launcher_round.png"));
  }

  const icon256 = path.join(rootDir, "crates", "app-gpui", "assets", "icons", "icon-256.png");
  if (existsSync(icon256)) {
    const drawableDir = path.join(resDir, "drawable");
    mkdirSync(drawableDir, { recursive: true });
    copyFileSync(icon256, path.join(drawableDir, "ic_launcher_foreground.png"));
  }
}

function detectAndroidEnv(baseEnv) {
  const env = { ...baseEnv };
  const home = os.homedir();

  // 1. Detect Android SDK (including local.properties and C:\Android\Sdk on Windows)
  const localPropsPath = path.join(rootDir, "crates", "mobile", "android", "local.properties");
  let localPropsSdk = "";
  if (existsSync(localPropsPath)) {
    for (const line of readFileSync(localPropsPath, "utf8").split(/\r?\n/)) {
      const trimmed = line.trim();
      if (trimmed.startsWith("sdk.dir=")) {
        localPropsSdk = trimmed
          .slice("sdk.dir=".length)
          .replace(/\\:/g, ":")
          .replace(/\\\\/g, "\\");
        break;
      }
    }
  }

  const sdkCandidates = [
    env.ANDROID_HOME,
    env.ANDROID_SDK_ROOT,
    localPropsSdk,
    ...(process.platform === "win32"
      ? [
          path.join(env.LOCALAPPDATA || path.join(home, "AppData", "Local"), "Android", "Sdk"),
          "C:\\Android\\Sdk",
        ]
      : process.platform === "darwin"
        ? [path.join(home, "Library", "Android", "sdk")]
        : [path.join(home, "Android", "Sdk")]),
  ].filter(Boolean);

  const sdkPath = sdkCandidates.find((p) => existsSync(p));
  if (sdkPath) {
    env.ANDROID_HOME = sdkPath;
    env.ANDROID_SDK_ROOT = sdkPath;
  }

  // 2. Detect Android NDK
  let ndkPath = env.ANDROID_NDK_HOME || env.NDK_HOME;
  if ((!ndkPath || !existsSync(ndkPath)) && sdkPath) {
    const ndkRoot = path.join(sdkPath, "ndk");
    if (existsSync(ndkRoot)) {
      const versions = readdirSync(ndkRoot).sort();
      if (versions.length > 0) {
        ndkPath = path.join(ndkRoot, versions[versions.length - 1]);
      }
    }
  }
  if (ndkPath && existsSync(ndkPath)) {
    env.ANDROID_NDK_HOME = ndkPath;
    env.NDK_HOME = ndkPath;
  }

  // 3. Detect JAVA_HOME on Windows if not configured
  if ((!env.JAVA_HOME || !existsSync(env.JAVA_HOME)) && process.platform === "win32") {
    const jdkRoots = [
      "C:\\Program Files\\Microsoft",
      "C:\\Program Files\\Eclipse Adoptium",
      "C:\\Program Files\\Java",
      "C:\\Program Files\\Android\\Android Studio\\jbr",
    ];
    for (const root of jdkRoots) {
      if (!existsSync(root)) continue;
      if (root.endsWith("jbr")) {
        env.JAVA_HOME = root;
        break;
      }
      const dirs = readdirSync(root)
        .filter((d) => d.toLowerCase().startsWith("jdk"))
        .sort()
        .reverse();
      if (dirs.length > 0) {
        env.JAVA_HOME = path.join(root, dirs[0]);
        break;
      }
    }
  }

  return { env, sdkPath, ndkPath };
}

function buildAndroid(buildConfig) {
  console.log("\n====================================================");
  console.log("  Building Familion for Android (arm64-v8a)");
  console.log("====================================================");

  const { env: cargoEnv, sdkPath, ndkPath } = detectAndroidEnv(buildConfig.cargoEnv);
  if (!ndkPath) {
    console.error(
      "Android NDK not found. Install Android NDK via Android Studio SDK Manager or set ANDROID_NDK_HOME.",
    );
    process.exit(1);
  }

  console.log(`  ANDROID_HOME:     ${sdkPath || "(not set)"}`);
  console.log(`  ANDROID_NDK_HOME: ${ndkPath}`);
  console.log(`  JAVA_HOME:        ${cargoEnv.JAVA_HOME || "(system default)"}`);

  const androidDir = path.join(rootDir, "crates", "mobile", "android");
  syncAndroidLauncherIcons(androidDir);

  const jniLibsDir = path.join(androidDir, "app", "src", "main", "jniLibs");

  runCommand(
    "cargo",
    [
      "ndk",
      "-t",
      "arm64-v8a",
      "-o",
      jniLibsDir,
      "--platform",
      "26",
      "build",
      "--release",
      "-p",
      "umuryango-mobile",
    ],
    { env: cargoEnv },
  );

  // Clean any stray intermediate .so files
  const arm64Dir = path.join(jniLibsDir, "arm64-v8a");
  if (existsSync(arm64Dir)) {
    for (const file of readdirSync(arm64Dir)) {
      if (file !== "libumuryango_mobile.so" && file.endsWith(".so")) {
        rmSync(path.join(arm64Dir, file), { force: true });
      }
    }
  }

  const gradleEnv = { ...cargoEnv, ...buildConfig.androidSigningOverrides };
  const gradlew = process.platform === "win32" ? path.join(androidDir, "gradlew.bat") : "./gradlew";

  if (cli.buildAab) {
    runCommand(gradlew, ["bundlePlayRelease", "-PallowDebugSigning=true"], {
      cwd: androidDir,
      env: gradleEnv,
    });
    const aabSource = path.join(
      androidDir,
      "app",
      "build",
      "outputs",
      "bundle",
      "playRelease",
      "app-play-release.aab",
    );
    const outAab = path.join(distDir, "familion-android-arm64.aab");
    copyFileSync(aabSource, outAab);
    const { hash, shaPath } = writeSha256(outAab);
    console.log(`\n[Android AAB Build Complete]`);
    console.log(`  Bundle: ${outAab}`);
    console.log(`  SHA256: ${hash} (${shaPath})`);
    return;
  }

  runCommand(gradlew, ["assemblePlayRelease", "-PallowDebugSigning=true"], {
    cwd: androidDir,
    env: gradleEnv,
  });

  const apkCandidates = [
    path.join(
      androidDir,
      "app",
      "build",
      "outputs",
      "apk",
      "play",
      "release",
      "app-play-release.apk",
    ),
    path.join(
      androidDir,
      "app",
      "build",
      "outputs",
      "apk",
      "play",
      "release",
      "app-play-release-unsigned.apk",
    ),
  ];

  const apkSource = apkCandidates.find((p) => existsSync(p));
  if (!apkSource) {
    console.error(`Expected Android APK not found. Checked:\n  ${apkCandidates.join("\n  ")}`);
    process.exit(1);
  }

  const outApk = path.join(distDir, "familion-android-arm64.apk");
  copyFileSync(apkSource, outApk);
  const { hash, shaPath } = writeSha256(outApk);

  console.log(`\n[Android APK Build Complete]`);
  console.log(`  APK:    ${outApk}`);
  console.log(`  SHA256: ${hash} (${shaPath})`);

  if (cli.shouldInstall) {
    const adbBin =
      sdkPath &&
      existsSync(
        path.join(sdkPath, "platform-tools", process.platform === "win32" ? "adb.exe" : "adb"),
      )
        ? path.join(sdkPath, "platform-tools", process.platform === "win32" ? "adb.exe" : "adb")
        : "adb";

    runCommand(adbBin, ["install", "-r", outApk], { env: gradleEnv });
    runCommand(
      adbBin,
      [
        "shell",
        "am",
        "start",
        "-n",
        "rw.umuryango.app/dev.gpui.mobile.MainActivity",
        "-a",
        "android.intent.action.MAIN",
        "-c",
        "android.intent.category.LAUNCHER",
      ],
      { env: gradleEnv },
    );
  }
}

console.log("Resolving Familion release build configuration...");
const buildConfig = resolveReleaseBuildConfig();

if (cli.targetArg === "windows" || cli.targetArg === "win") {
  buildWindows(buildConfig);
} else if (cli.targetArg === "android" || cli.targetArg === "apk") {
  buildAndroid(buildConfig);
} else if (cli.targetArg === "all" || cli.targetArg === "both") {
  buildWindows(buildConfig);
  buildAndroid(buildConfig);
} else {
  console.error(
    `Unknown build target '${cli.targetArg}'. Expected 'windows', 'android', or 'all'.`,
  );
  process.exit(1);
}
