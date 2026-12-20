#!/usr/bin/env bun
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (!token.startsWith("--")) continue;
    const key = token.slice(2);
    const next = argv[i + 1];
    if (next !== undefined && !next.startsWith("--")) {
      out[key] = next;
      i += 1;
    } else {
      out[key] = "true";
    }
  }
  return out;
}

function canonicalizeJson(value) {
  if (Array.isArray(value)) {
    return value.map(canonicalizeJson);
  }
  if (value !== null && typeof value === "object") {
    const sorted = {};
    const keys = Object.keys(value).sort();
    for (const key of keys) {
      sorted[key] = canonicalizeJson(value[key]);
    }
    return sorted;
  }
  return value;
}

function sha256FileHex(filePath) {
  const shaPath = `${filePath}.sha256`;
  if (existsSync(shaPath)) {
    const raw = readFileSync(shaPath, "utf8").trim().split(/\s+/)[0];
    if (/^[0-9a-fA-F]{64}$/.test(raw)) {
      return raw.toLowerCase();
    }
  }
  return createHash("sha256").update(readFileSync(filePath)).digest("hex");
}

const args = parseArgs(process.argv.slice(2));
const rootDir = process.cwd();
const distDir = path.resolve(rootDir, args["dist-dir"] || "dist");
mkdirSync(distDir, { recursive: true });

const cargoToml = readFileSync(path.join(rootDir, "Cargo.toml"), "utf8");
const cargoVersion = cargoToml.match(/^version\s*=\s*"([^"]+)"/m)?.[1]?.trim() || "0.1.1";

const versionName = (args.version || cargoVersion).replace(/^v/, "");
const buildNumber =
  Number.parseInt(args.build || process.env.FAMILION_BUILD_NUMBER || "1", 10) || 1;
const isMandatory = String(args.mandatory || "false").toLowerCase() === "true";
const notesEn =
  args["notes-en"] ||
  `Release ${versionName} (build ${buildNumber}): bug fixes and offline sync updates.`;
const notesRw =
  args["notes-rw"] ||
  `Verisiyo ${versionName} (build ${buildNumber}): ibikosorwa n'imikorere myiza.`;
const baseDownloadUrl = (
  args["base-url"] || "https://github.com/brunorwanda4/familion/releases/latest/download"
).replace(/\/+$/, "");

const enJson = JSON.parse(readFileSync(path.join(rootDir, "locales", "en.json"), "utf8"));
const rwJson = JSON.parse(readFileSync(path.join(rootDir, "locales", "rw.json"), "utf8"));
const validationRules = {
  max_transaction_amount_rwf: 1_000_000_000,
  min_password_length: 8,
  require_handover_note: false,
};
const featureFlags = {};

const canonicalOta = canonicalizeJson({
  en_json: enJson,
  rw_json: rwJson,
  validation_rules: validationRules,
  feature_flags: featureFlags,
});
const otaBundleHash = createHash("sha256")
  .update(JSON.stringify(canonicalOta), "utf8")
  .digest("hex");

const nowIso = new Date().toISOString();
const otaBundleFile = args["ota-file"] || "ota-bundle.json";
const otaBundlePath = path.join(distDir, otaBundleFile);
const otaBundlePayload = {
  bundle_version: buildNumber,
  bundle_hash: otaBundleHash,
  en_json: enJson,
  rw_json: rwJson,
  validation_rules: validationRules,
  feature_flags: featureFlags,
  updated_at: nowIso,
};
writeFileSync(otaBundlePath, `${JSON.stringify(otaBundlePayload, null, 2)}\n`, "utf8");
const otaFileSha = createHash("sha256").update(readFileSync(otaBundlePath)).digest("hex");
writeFileSync(`${otaBundlePath}.sha256`, `${otaFileSha}  ${otaBundleFile}\n`, "utf8");

const artifactCandidates = [
  { platform: "android", file: args["android-file"] || "familion-android-arm64.apk" },
  { platform: "windows", file: args["windows-file"] || "familion-windows-x86_64.exe" },
  { platform: "linux", file: args["linux-file"] || "familion-linux-x86_64" },
  { platform: "macos", file: args["macos-file"] || "familion-macos-arm64" },
];

const platforms = {};
for (const entry of artifactCandidates) {
  const fullPath = path.join(distDir, entry.file);
  if (!existsSync(fullPath)) continue;
  platforms[entry.platform] = {
    platform: entry.platform,
    version_name: versionName,
    build_number: buildNumber,
    sha256: sha256FileHex(fullPath),
    download_url: `${baseDownloadUrl}/${entry.file}`,
    is_mandatory: isMandatory,
    release_notes_en: notesEn,
    release_notes_rw: notesRw,
    created_at: nowIso,
  };
}

const manifestPath = path.join(distDir, "release-manifest.json");
const manifest = {
  version_name: versionName,
  build_number: buildNumber,
  is_mandatory: isMandatory,
  ota_bundle_url: `${baseDownloadUrl}/${otaBundleFile}`,
  ota_bundle_hash: otaBundleHash,
  platforms,
};
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");

console.log(`Generated ${otaBundlePath} (ota_bundle_hash=${otaBundleHash})`);
console.log(`Generated ${manifestPath} (platforms=${Object.keys(platforms).join(", ") || "none"})`);
