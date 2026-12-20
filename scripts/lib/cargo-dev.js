// Shared Rust dev-service definitions and runners.
// Used by dev-all.js, dev-backend.js and dev-native.js so watch paths,
// cargo commands and process-tree handling live in exactly one place.
import { spawn } from "node:child_process";
import { existsSync, statSync, watch as fsWatch } from "node:fs";
import path from "node:path";

// Paths are relative to the repo root. Shared crates appear in both lists,
// so a change there restarts both services.
const SHARED_WATCH = ["crates/core-domain", "crates/i18n", "locales", "Cargo.toml"];

export const RUST_SERVICES = {
  backend: {
    name: "backend",
    cargoArgs: ["run", "-p", "umuryango-api-server", "--bin", "umuryango-api-server"],
    watch: ["crates/api-server", "migrations", ".env", ...SHARED_WATCH],
  },
  native: {
    name: "native",
    cargoArgs: ["run", "-p", "umuryango-app"],
    watch: [
      "crates/app-gpui",
      "crates/storage-local",
      "crates/api-client",
      "assets",
      ...SHARED_WATCH,
    ],
  },
};

export const DEBOUNCE_MS = 400;
export const KILL_TIMEOUT_MS = 5000;
export const CARGO_WATCH_INSTALL = "cargo install cargo-watch --locked";

// Files written by crates/app-gpui/build.rs plus editor temp files.
// Watching them would trigger rebuild loops.
const IGNORE_GLOBS = [
  "**/*.ico",
  "**/*.icns",
  "**/icon-*",
  "**/logo-*-256.png",
  "**/logo-256.png",
  "**/AppIcon*",
  "**/ic_launcher*",
  "**/*.desktop",
  "**/*~",
  "**/*.swp",
  "**/*.tmp",
];
const IGNORED_DIRS = new Set(["target", "node_modules", ".next", ".git", "dist", "out"]);

export function hasCargoWatch() {
  return Bun.which("cargo-watch") !== null;
}

export function existingPaths(paths) {
  return paths.filter((p) => existsSync(p));
}

export function cargoRunCommand(service) {
  return ["cargo", ...service.cargoArgs];
}

// cargo-watch keeps the process alive, rebuilds on change and kills the whole
// process group of the previous run (so the old binary never holds a port).
export function cargoWatchCommand(service) {
  const cmd = ["cargo", "watch", "--why", "--delay", String(DEBOUNCE_MS / 1000)];
  for (const p of existingPaths(service.watch)) cmd.push("--watch", p);
  for (const glob of IGNORE_GLOBS) cmd.push("--ignore", glob);
  cmd.push("--exec", service.cargoArgs.join(" "));
  return cmd;
}

export function isIgnoredPath(filename) {
  if (!filename) return true;
  const segments = filename.split(/[\\/]/);
  if (segments.some((seg) => IGNORED_DIRS.has(seg))) return true;
  const base = segments.at(-1) ?? "";
  return /\.(ico|icns|desktop|swp|tmp)$|~$|^icon-|^logo-.*256\.png$|^AppIcon|^ic_launcher/i.test(
    base,
  );
}

export function spawnTree(cmd, options = {}) {
  const [command, ...args] = cmd;
  return spawn(command, args, {
    stdio: "inherit",
    ...options,
    // Own process group on POSIX, so the whole tree (cargo -> binary) can be killed.
    detached: process.platform !== "win32",
  });
}

export function killTree(child, signal = "SIGTERM") {
  if (!child || child.pid == null) return Promise.resolve();
  if (process.platform === "win32") {
    // taskkill /T kills the whole tree (cargo -> built binary)
    return new Promise((resolve) => {
      const killer = spawn("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
      killer.once("exit", resolve);
      killer.once("error", resolve);
    });
  }
  try {
    process.kill(-child.pid, signal);
  } catch {
    try {
      child.kill(signal);
    } catch {}
  }
  return Promise.resolve();
}

export async function stopTree(child) {
  if (!child) return;
  if (child.exitCode === null && child.signalCode === null) {
    const exited = new Promise((resolve) => child.once("exit", resolve));
    await killTree(child, "SIGINT");
    await Promise.race([exited, new Promise((resolve) => setTimeout(resolve, KILL_TIMEOUT_MS))]);
  }
  // Kill leftovers (e.g. the compiled API server still holding port 4433)
  await killTree(child, "SIGKILL");
}

function runOnce(cmd) {
  const child = spawnTree(cmd);
  const stop = () => killTree(child, "SIGINT");
  process.on("SIGINT", stop);
  process.on("SIGTERM", stop);
  child.on("exit", (code) => process.exit(code ?? 0));
}

/**
 * Watches a service's paths while filtering ignored outputs and spurious Windows
 * metadata/read events (where mtime is older than watcher startup or unchanged).
 */
export function watchServicePaths(watchPaths, onChange, onMissing) {
  const watcherStartMs = Date.now();
  const lastSeen = new Map();
  const watchers = [];
  let timer = null;
  let lastFile = "";

  for (const rel of watchPaths) {
    const abs = path.resolve(process.cwd(), rel);
    if (!existsSync(abs)) {
      onMissing?.(abs);
      continue;
    }

    const isDir = statSync(abs).isDirectory();
    const watcher = fsWatch(abs, isDir ? { recursive: true } : {}, (eventType, filename) => {
      const displayFile = filename ?? (isDir ? path.basename(abs) : rel);
      if (isIgnoredPath(displayFile)) return;

      const targetPath = isDir && filename ? path.resolve(abs, filename) : abs;
      try {
        const st = statSync(targetPath);
        if (st.isDirectory()) return;
        // Ignore spurious Windows ReadDirectoryChangesW events for unmodified files.
        if (eventType === "change" && st.mtimeMs < watcherStartMs) return;
        const stamp = `${st.mtimeMs}:${st.size}`;
        if (lastSeen.get(targetPath) === stamp) return;
        lastSeen.set(targetPath, stamp);
      } catch {
        // File removed/renamed: allow rebuild if it was a real file event.
        if (isDir && !filename) return;
        lastSeen.delete(targetPath);
      }

      lastFile = displayFile;
      clearTimeout(timer);
      timer = setTimeout(() => onChange(lastFile), DEBOUNCE_MS);
    });
    watchers.push(watcher);
  }

  return () => {
    clearTimeout(timer);
    for (const w of watchers) w.close();
  };
}

// Fallback used only when cargo-watch is not installed.
function runWithFsWatcher(service) {
  const cmd = cargoRunCommand(service);
  let child = spawnTree(cmd);
  let chain = Promise.resolve();
  let pendingRestart = false;
  let stopping = false;

  const restart = (file) => {
    if (stopping || pendingRestart) return;
    pendingRestart = true;
    chain = chain.then(async () => {
      pendingRestart = false;
      if (stopping) return;
      console.log(`[${service.name}] change in ${file}, rebuilding...`);
      await stopTree(child);
      if (!stopping) child = spawnTree(cmd);
    });
  };

  const stopWatching = watchServicePaths(service.watch, restart);

  const stop = async () => {
    if (stopping) return;
    stopping = true;
    stopWatching();
    await stopTree(child);
    process.exit(0);
  };
  process.on("SIGINT", stop);
  process.on("SIGTERM", stop);
}

export function runRustService(key, { watch }) {
  const service = RUST_SERVICES[key];
  if (!watch) return runOnce(cargoRunCommand(service));
  if (hasCargoWatch()) return runOnce(cargoWatchCommand(service));

  console.warn(
    `[${service.name}] cargo-watch not found, using the built-in watcher. ` +
      `For faster, cleaner restarts run: ${CARGO_WATCH_INSTALL}`,
  );
  return runWithFsWatcher(service);
}
