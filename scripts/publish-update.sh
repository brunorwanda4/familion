#!/usr/bin/env bash
# Automated Self-Update & OTA Release Publisher for Familion
# Increments .build_number, builds signed Android APK + Windows EXE + OTA bundle,
# verifies SHA-256 digests, and uploads artifacts to POST /api/v1/releases/publish.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT_DIR}"

if [[ -f ".env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source ".env" || true
  set +a
fi

API_URL="${FAMILION_API_URL:-${UMURYANGO_API_URL:-${API_URL:-http://127.0.0.1:4433}}}"
RELEASE_TOKEN="${RELEASE_TOKEN:-${ADMIN_SECRET:-}}"
IS_MANDATORY="false"
NO_BUMP="false"
PUBLISH_OTA="true"
PUBLISH_WINDOWS="true"
PUBLISH_ANDROID="true"
VERSION_NAME=""
NOTES_EN="${RELEASE_NOTES_EN:-Bug fixes, stability improvements, and latest translations.}"
NOTES_RW="${RELEASE_NOTES_RW:-Ibikosorwa by'imikorere myiza n'amasobanura mashya.}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --api-url) API_URL="$2"; shift 2 ;;
    --token) RELEASE_TOKEN="$2"; shift 2 ;;
    --version) VERSION_NAME="$2"; shift 2 ;;
    --notes-en) NOTES_EN="$2"; shift 2 ;;
    --notes-rw) NOTES_RW="$2"; shift 2 ;;
    --mandatory) IS_MANDATORY="true"; shift ;;
    --no-bump) NO_BUMP="true"; shift ;;
    --ota-only) PUBLISH_OTA="true"; PUBLISH_WINDOWS="false"; PUBLISH_ANDROID="false"; shift ;;
    --windows-only) PUBLISH_OTA="false"; PUBLISH_WINDOWS="true"; PUBLISH_ANDROID="false"; shift ;;
    --android-only) PUBLISH_OTA="false"; PUBLISH_WINDOWS="false"; PUBLISH_ANDROID="true"; shift ;;
    -h|--help)
      cat <<'EOF'
Usage: scripts/publish-update.sh [options]
  --api-url <url>      Backend base URL (default: $FAMILION_API_URL, $UMURYANGO_API_URL, or http://127.0.0.1:4433)
  --token <secret>     Release upload token (default: $RELEASE_TOKEN or $ADMIN_SECRET)
  --version <x.y.z>    Override version_name (default: Cargo.toml workspace version)
  --notes-en <text>    English release notes
  --notes-rw <text>    Kinyarwanda release notes
  --mandatory          Mark release as mandatory
  --no-bump            Do not increment .build_number
  --ota-only           Build & publish only the OTA bundle
  --windows-only       Build & publish only the Windows .exe
  --android-only       Build & publish only the Android .apk
EOF
      exit 0 ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1 ;;
  esac
done

if [[ -z "${RELEASE_TOKEN}" ]]; then
  echo "Error: RELEASE_TOKEN (or --token) is required to call /api/v1/releases/publish." >&2
  exit 1
fi

if [[ -z "${VERSION_NAME}" ]]; then
  VERSION_NAME="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
  VERSION_NAME="${VERSION_NAME:-0.1.0}"
fi

BUILD_FILE="${ROOT_DIR}/.build_number"
CURRENT_BUILD=1
if [[ -f "${BUILD_FILE}" ]]; then
  RAW_BUILD="$(tr -d '[:space:]' < "${BUILD_FILE}")"
  if [[ "${RAW_BUILD}" =~ ^[0-9]+$ ]]; then
    CURRENT_BUILD="${RAW_BUILD}"
  fi
fi

if [[ "${NO_BUMP}" == "true" ]]; then
  BUILD_NUMBER="${CURRENT_BUILD}"
else
  BUILD_NUMBER="$((CURRENT_BUILD + 1))"
  printf '%s\n' "${BUILD_NUMBER}" > "${BUILD_FILE}"
fi

export FAMILION_BUILD_NUMBER="${BUILD_NUMBER}"
API_URL="${API_URL%/}"
DIST_DIR="${ROOT_DIR}/dist"
mkdir -p "${DIST_DIR}"

sha256_file() {
  local target="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "${target}" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "${target}" | awk '{print $1}'
  elif command -v python3 >/dev/null 2>&1; then
    python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "${target}"
  else
    echo "Error: no sha256 tool found (sha256sum, shasum, or python3)." >&2
    exit 1
  fi
}

publish_artifact() {
  local platform="$1"
  local file_field="$2"
  local file_path="$3"
  local upload_name="$4"
  local sha_hex="$5"

  echo "--> Publishing ${platform} v${VERSION_NAME} (build #${BUILD_NUMBER}) to ${API_URL}/api/v1/releases/publish..."
  curl -fsS -X POST "${API_URL}/api/v1/releases/publish" \
    -H "X-Release-Token: ${RELEASE_TOKEN}" \
    -F "platform=${platform}" \
    -F "version_name=${VERSION_NAME}" \
    -F "build_number=${BUILD_NUMBER}" \
    -F "sha256=${sha_hex}" \
    -F "is_mandatory=${IS_MANDATORY}" \
    -F "release_notes_en=${NOTES_EN}" \
    -F "release_notes_rw=${NOTES_RW}" \
    -F "${file_field}=@${file_path};filename=${upload_name}"
  echo ""
}

package_ota_bundle() {
  local out_file="${DIST_DIR}/ota-bundle-b${BUILD_NUMBER}.json"
  if command -v bun >/dev/null 2>&1; then
    bun -e '
      import { readFileSync, writeFileSync } from "node:fs";
      const en = JSON.parse(readFileSync("locales/en.json", "utf8"));
      const rw = JSON.parse(readFileSync("locales/rw.json", "utf8"));
      const bundle = {
        en_json: en,
        rw_json: rw,
        validation_rules: {
          max_transaction_amount_rwf: 1000000000,
          min_password_length: 8,
          require_handover_note: false
        },
        feature_flags: {}
      };
      writeFileSync(process.argv[1], JSON.stringify(bundle, null, 2));
    ' "${out_file}"
  elif command -v python3 >/dev/null 2>&1; then
    python3 -c '
import json, sys
en = json.load(open("locales/en.json", encoding="utf-8"))
rw = json.load(open("locales/rw.json", encoding="utf-8"))
bundle = {
    "en_json": en,
    "rw_json": rw,
    "validation_rules": {
        "max_transaction_amount_rwf": 1000000000,
        "min_password_length": 8,
        "require_handover_note": False,
    },
    "feature_flags": {},
}
with open(sys.argv[1], "w", encoding="utf-8") as f:
    json.dump(bundle, f, ensure_ascii=False, indent=2)
' "${out_file}"
  else
    echo "Error: bun or python3 required to package OTA bundle JSON." >&2
    exit 1
  fi

  local ota_sha
  ota_sha="$(sha256_file "${out_file}")"
  printf '%s  %s\n' "${ota_sha}" "$(basename "${out_file}")" > "${out_file}.sha256"
  publish_artifact "ota" "ota_bundle" "${out_file}" "ota-bundle-b${BUILD_NUMBER}.json" "${ota_sha}"
}

build_and_publish_windows() {
  local uname_s
  uname_s="$(uname -s 2>/dev/null || echo unknown)"
  local target_flag=()
  local target_bin="${ROOT_DIR}/target/release/familion.exe"

  if [[ "${uname_s}" != MINGW* && "${uname_s}" != MSYS* && "${uname_s}" != CYGWIN* ]]; then
    if rustup target list --installed 2>/dev/null | grep -qx "x86_64-pc-windows-gnu"; then
      target_flag=(--target x86_64-pc-windows-gnu)
      target_bin="${ROOT_DIR}/target/x86_64-pc-windows-gnu/release/familion.exe"
    else
      echo "Skipping Windows binary build on non-Windows host (${uname_s}); use CI workflow for cross-OS builds." >&2
      return 0
    fi
  fi

  echo "--> Building Windows binary (build #${BUILD_NUMBER})..."
  cargo build --release -p umuryango-app --bin familion "${target_flag[@]}"
  if [[ ! -f "${target_bin}" ]]; then
    echo "Error: Windows binary missing at ${target_bin}" >&2
    exit 1
  fi

  local out_exe="${DIST_DIR}/familion-windows-b${BUILD_NUMBER}.exe"
  cp "${target_bin}" "${out_exe}"
  local win_sha
  win_sha="$(sha256_file "${out_exe}")"
  printf '%s  %s\n' "${win_sha}" "$(basename "${out_exe}")" > "${out_exe}.sha256"
  publish_artifact "windows" "file" "${out_exe}" "familion-windows-b${BUILD_NUMBER}.exe" "${win_sha}"
}

ensure_android_keystore() {
  local ks_dir="${ROOT_DIR}/android/keystore"
  local ks_path="${ANDROID_KEYSTORE_PATH:-${ks_dir}/umuryango-release.jks}"
  local ks_pass="${ANDROID_KEYSTORE_PASSWORD:-umuryango-dev-store}"
  local key_alias="${ANDROID_KEY_ALIAS:-umuryango}"
  local key_pass="${ANDROID_KEY_PASSWORD:-umuryango-dev-key}"

  mkdir -p "${ks_dir}"
  if [[ ! -f "${ks_path}" ]]; then
    if ! command -v keytool >/dev/null 2>&1; then
      echo "Error: keystore missing at ${ks_path} and keytool is not installed." >&2
      exit 1
    fi
    echo "--> Creating persistent Android signing keystore at ${ks_path}..."
    keytool -genkeypair -v \
      -keystore "${ks_path}" \
      -storepass "${ks_pass}" \
      -alias "${key_alias}" \
      -keypass "${key_pass}" \
      -keyalg RSA \
      -keysize 2048 \
      -validity 10000 \
      -dname "CN=Umuryango Ledger, OU=Mobile, O=Umuryango, L=Kigali, C=RW"
  fi
  echo "${ks_path}"
}

build_and_publish_android() {
  if ! command -v cargo-apk >/dev/null 2>&1 && ! cargo apk --version >/dev/null 2>&1; then
    echo "Skipping Android APK build: cargo-apk is not installed (cargo install cargo-apk)." >&2
    return 0
  fi

  local ks_path
  ks_path="$(ensure_android_keystore)"
  local ks_pass="${ANDROID_KEYSTORE_PASSWORD:-umuryango-dev-store}"
  local key_alias="${ANDROID_KEY_ALIAS:-umuryango}"
  local key_pass="${ANDROID_KEY_PASSWORD:-umuryango-dev-key}"

  echo "--> Building Android APK (build #${BUILD_NUMBER})..."
  cargo apk build --release -p umuryango-app

  local raw_apk
  raw_apk="$(find "${ROOT_DIR}/target/release/apk" -maxdepth 2 -name "*.apk" | head -n 1 || true)"
  if [[ -z "${raw_apk}" || ! -f "${raw_apk}" ]]; then
    echo "Error: built APK not found in target/release/apk." >&2
    exit 1
  fi

  local aligned_apk="${DIST_DIR}/familion-android-b${BUILD_NUMBER}-aligned.apk"
  local signed_apk="${DIST_DIR}/familion-android-b${BUILD_NUMBER}.apk"

  local sdk_dir="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
  local build_tools_dir=""
  if [[ -n "${sdk_dir}" && -d "${sdk_dir}/build-tools" ]]; then
    build_tools_dir="$(find "${sdk_dir}/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1 || true)"
  fi

  local zipalign_bin=""
  local apksigner_bin=""
  if [[ -n "${build_tools_dir}" ]]; then
    [[ -x "${build_tools_dir}/zipalign" ]] && zipalign_bin="${build_tools_dir}/zipalign"
    [[ -x "${build_tools_dir}/zipalign.exe" ]] && zipalign_bin="${build_tools_dir}/zipalign.exe"
    [[ -x "${build_tools_dir}/apksigner" ]] && apksigner_bin="${build_tools_dir}/apksigner"
    [[ -x "${build_tools_dir}/apksigner.bat" ]] && apksigner_bin="${build_tools_dir}/apksigner.bat"
  fi
  command -v zipalign >/dev/null 2>&1 && zipalign_bin="${zipalign_bin:-zipalign}"
  command -v apksigner >/dev/null 2>&1 && apksigner_bin="${apksigner_bin:-apksigner}"

  if [[ -n "${zipalign_bin}" ]]; then
    "${zipalign_bin}" -f 4 "${raw_apk}" "${aligned_apk}"
  else
    cp "${raw_apk}" "${aligned_apk}"
  fi

  if [[ -n "${apksigner_bin}" ]]; then
    "${apksigner_bin}" sign \
      --ks "${ks_path}" \
      --ks-pass "pass:${ks_pass}" \
      --ks-key-alias "${key_alias}" \
      --key-pass "pass:${key_pass}" \
      --out "${signed_apk}" \
      "${aligned_apk}"
    rm -f "${aligned_apk}"
  else
    mv "${aligned_apk}" "${signed_apk}"
    if command -v jarsigner >/dev/null 2>&1; then
      jarsigner -keystore "${ks_path}" -storepass "${ks_pass}" -keypass "${key_pass}" "${signed_apk}" "${key_alias}"
    else
      echo "Warning: neither apksigner nor jarsigner found; uploaded APK retains cargo-apk signature." >&2
    fi
  fi

  local apk_sha
  apk_sha="$(sha256_file "${signed_apk}")"
  printf '%s  %s\n' "${apk_sha}" "$(basename "${signed_apk}")" > "${signed_apk}.sha256"
  publish_artifact "android" "file" "${signed_apk}" "familion-android-b${BUILD_NUMBER}.apk" "${apk_sha}"
}

echo "=== Publishing Familion v${VERSION_NAME} (Build #${BUILD_NUMBER}) ==="
[[ "${PUBLISH_OTA}" == "true" ]] && package_ota_bundle
[[ "${PUBLISH_WINDOWS}" == "true" ]] && build_and_publish_windows
[[ "${PUBLISH_ANDROID}" == "true" ]] && build_and_publish_android
echo "=== Release publish complete (Build #${BUILD_NUMBER}) ==="
