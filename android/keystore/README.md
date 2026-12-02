# Android Persistent Signing Keystore

Place your persistent release keystore here (`umuryango-release.jks`) or let `scripts/publish-update.sh` generate a local persistent keystore (`android/keystore/umuryango-release.jks`) automatically on first run.

Keeping the **same signing certificate** across builds enables Android in-place APK upgrades via `FileProvider` + `ACTION_VIEW` without uninstalling or losing local SQLite data.

> Sensitive `.jks` / `.keystore` files are excluded from Git via `.gitignore`; in CI, provide `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD` secrets.
