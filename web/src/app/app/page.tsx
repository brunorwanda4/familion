"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { AlertTriangle, ArrowLeft, Download, Loader2, RefreshCw, Terminal } from "lucide-react";

interface RuntimeBuildInfo {
  version: string;
  js: string;
  wasm: string;
  wasmBytes: number;
  builtAt: string;
}

interface WasmModule {
  default: (opts: { module_or_path: BufferSource }) => Promise<unknown>;
  run: (dark?: boolean) => Promise<void> | void;
}

type LoadState =
  | { kind: "loading"; progress: number; stage: string }
  | { kind: "ready" }
  | { kind: "unsupported"; reason: string }
  | { kind: "not-built" }
  | { kind: "error"; message: string };

let appLoaded = false;
let appLoadingPromise: Promise<void> | null = null;
const capturedLogs: string[] = [];

function recordDiagnostic(entry: string) {
  const line = `[${new Date().toISOString()}] ${entry}`;
  capturedLogs.push(line);
  if (capturedLogs.length > 100) {
    capturedLogs.shift();
  }
}

function hasGraphicsSupport(): boolean {
  if (typeof navigator !== "undefined" && "gpu" in navigator) {
    return true;
  }
  if (typeof document !== "undefined") {
    const testCanvas = document.createElement("canvas");
    return Boolean(testCanvas.getContext("webgl2"));
  }
  return false;
}

async function fetchWasmWithProgress(
  url: string,
  expectedBytes: number,
  onProgress: (pct: number) => void,
): Promise<Uint8Array<ArrayBuffer>> {
  const res = await fetch(url, { cache: "no-store" });
  if (!res.ok) {
    throw new Error(`Failed to fetch WASM binary (${res.status} ${res.statusText})`);
  }

  const headerLength = Number(res.headers.get("content-length") || 0);
  const totalBytes = headerLength > 0 ? headerLength : expectedBytes;

  if (!res.body) {
    const buf = await res.arrayBuffer();
    onProgress(100);
    return new Uint8Array(buf);
  }

  const reader = res.body.getReader();
  const chunks: Uint8Array[] = [];
  let received = 0;

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    if (value) {
      chunks.push(value);
      received += value.byteLength;
      if (totalBytes > 0) {
        onProgress(Math.min(99, Math.round((received / totalBytes) * 100)));
      }
    }
  }

  const combined = new Uint8Array(new ArrayBuffer(received));
  let offset = 0;
  for (const chunk of chunks) {
    combined.set(chunk, offset);
    offset += chunk.byteLength;
  }
  onProgress(100);
  return combined;
}

export default function GpuiAppPage() {
  const [state, setState] = useState<LoadState>({
    kind: "loading",
    progress: 0,
    stage: "Checking graphics support...",
  });
  const [showDiagnostics, setShowDiagnostics] = useState(false);
  const [diagnostics, setDiagnostics] = useState<string[]>([]);

  useEffect(() => {
    const origConsoleError = console.error;
    console.error = (...args: unknown[]) => {
      recordDiagnostic(`console.error: ${args.map(String).join(" ")}`);
      setDiagnostics([...capturedLogs]);
      origConsoleError(...args);
    };

    const onWindowError = (event: ErrorEvent) => {
      recordDiagnostic(`error: ${event.message}`);
      setDiagnostics([...capturedLogs]);
    };

    const onUnhandledRejection = (event: PromiseRejectionEvent) => {
      recordDiagnostic(`unhandledrejection: ${String(event.reason)}`);
      setDiagnostics([...capturedLogs]);
    };

    window.addEventListener("error", onWindowError);
    window.addEventListener("unhandledrejection", onUnhandledRejection);

    let active = true;

    async function boot() {
      if (appLoaded) {
        if (active) setState({ kind: "ready" });
        return;
      }

      if (!hasGraphicsSupport()) {
        if (active) {
          setState({
            kind: "unsupported",
            reason: "Your browser does not support WebGPU or WebGL2 required to render Familion.",
          });
        }
        return;
      }

      if (!appLoadingPromise) {
        appLoadingPromise = (async () => {
          const basePath = "/runtime";
          const buildRes = await fetch(`${basePath}/build.json`, { cache: "no-store" });
          if (!buildRes.ok) {
            throw Object.assign(new Error("Runtime build.json not found"), { code: "NOT_BUILT" });
          }

          const buildInfo = (await buildRes.json()) as RuntimeBuildInfo;
          if (!buildInfo.js || !buildInfo.wasm) {
            throw Object.assign(new Error("Invalid runtime build.json"), { code: "NOT_BUILT" });
          }

          if (active) {
            setState({ kind: "loading", progress: 2, stage: "Downloading WebAssembly runtime..." });
          }

          const bytes = await fetchWasmWithProgress(
            `${basePath}/${buildInfo.wasm}`,
            buildInfo.wasmBytes,
            (pct) => {
              if (active) {
                setState({
                  kind: "loading",
                  progress: pct,
                  stage: `Downloading WebAssembly runtime (${pct}%)...`,
                });
              }
            },
          );

          if (active) {
            setState({ kind: "loading", progress: 100, stage: "Starting Familion..." });
          }

          const jsUrl = `${basePath}/${buildInfo.js}`;
          const wasmModule = (await import(
            /* webpackIgnore: true */ /* @vite-ignore */ jsUrl
          )) as WasmModule;

          await wasmModule.default({ module_or_path: bytes });
          const isDark = document.documentElement.classList.contains("dark");
          await wasmModule.run(isDark);
          appLoaded = true;
        })();
      }

      try {
        await appLoadingPromise;
        if (active) {
          setState({ kind: "ready" });
        }
      } catch (err: unknown) {
        appLoadingPromise = null;
        const code = (err as { code?: string } | null)?.code;
        if (code === "NOT_BUILT") {
          if (active) setState({ kind: "not-built" });
          return;
        }
        const message = err instanceof Error ? err.message : String(err);
        recordDiagnostic(`boot failed: ${message}`);
        if (active) {
          setDiagnostics([...capturedLogs]);
          setState({ kind: "error", message });
        }
      }
    }

    boot();

    return () => {
      active = false;
      console.error = origConsoleError;
      window.removeEventListener("error", onWindowError);
      window.removeEventListener("unhandledrejection", onUnhandledRejection);
    };
  }, []);

  return (
    <div className="relative h-[100dvh] w-screen overflow-hidden pointer-events-none select-none">
      {state.kind === "loading" && (
        <div className="pointer-events-auto absolute inset-0 z-10 flex flex-col items-center justify-center bg-[#0b090a] text-[#ffffff] p-6">
          <div className="w-full max-w-sm flex flex-col items-center gap-5">
            <img
              src="/logo-white.png"
              alt="Familion Logo"
              width={56}
              height={56}
              className="object-contain"
            />
            <div className="w-full space-y-2">
              <div className="flex items-center justify-between text-xs text-[#b1a7a6]">
                <span className="inline-flex items-center gap-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-[#ba181b]" />
                  <span>{state.stage}</span>
                </span>
                <span className="font-mono tabular-nums">{state.progress}%</span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#161a1d]">
                <div
                  className="h-full bg-[#ba181b] transition-all duration-150"
                  style={{ width: `${state.progress}%` }}
                />
              </div>
            </div>
          </div>
        </div>
      )}

      {state.kind === "unsupported" && (
        <div className="pointer-events-auto absolute inset-0 z-20 flex items-center justify-center bg-[#0b090a] text-[#ffffff] p-6">
          <div className="max-w-md w-full rounded-lg bg-[#161a1d] border border-[#b1a7a6]/20 p-6 text-center space-y-4">
            <AlertTriangle className="w-8 h-8 text-[#e5383b] mx-auto" />
            <h1 className="text-lg font-bold font-archivo">Browser Graphics Unsupported</h1>
            <p className="text-sm text-[#b1a7a6]">{state.reason}</p>
            <div className="pt-2 flex justify-center gap-3">
              <Link
                href="/download"
                className="inline-flex items-center gap-2 rounded-md px-4 py-2 bg-[#ba181b] hover:bg-[#e5383b] text-white text-sm font-medium transition"
              >
                <Download className="w-4 h-4" />
                <span>Download Native App</span>
              </Link>
            </div>
          </div>
        </div>
      )}

      {state.kind === "not-built" && (
        <div className="pointer-events-auto absolute inset-0 z-20 flex items-center justify-center bg-[#0b090a] text-[#ffffff] p-6">
          <div className="max-w-md w-full rounded-lg bg-[#161a1d] border border-[#b1a7a6]/20 p-6 text-center space-y-4">
            <AlertTriangle className="w-8 h-8 text-[#e76f51] mx-auto" />
            <h1 className="text-lg font-bold font-archivo">Web App Not Built</h1>
            <p className="text-sm text-[#b1a7a6]">
              The WebAssembly runtime has not been built yet. Run{" "}
              <code className="px-1.5 py-0.5 rounded bg-[#0b090a] text-[#f5f3f4] font-mono text-xs">
                scripts/build-web.ps1
              </code>{" "}
              (or{" "}
              <code className="px-1.5 py-0.5 rounded bg-[#0b090a] text-[#f5f3f4] font-mono text-xs">
                scripts/build-web.sh
              </code>
              ) first.
            </p>
            <div className="pt-2 flex justify-center gap-3">
              <Link
                href="/download"
                className="inline-flex items-center gap-2 rounded-md px-4 py-2 bg-[#ba181b] hover:bg-[#e5383b] text-white text-sm font-medium transition"
              >
                <ArrowLeft className="w-4 h-4" />
                <span>Back to Home</span>
              </Link>
            </div>
          </div>
        </div>
      )}

      {state.kind === "error" && (
        <div className="pointer-events-auto absolute inset-0 z-20 flex items-center justify-center bg-[#0b090a] text-[#ffffff] p-6">
          <div className="max-w-lg w-full rounded-lg bg-[#161a1d] border border-[#e5383b]/40 p-6 space-y-4">
            <div className="flex items-center gap-3">
              <AlertTriangle className="w-6 h-6 text-[#e5383b] shrink-0" />
              <h1 className="text-lg font-bold font-archivo">Application Error</h1>
            </div>
            <p className="text-sm text-[#f5f3f4] font-mono break-words">{state.message}</p>
            <div className="flex flex-wrap items-center gap-3 pt-1">
              <button
                type="button"
                onClick={() => window.location.reload()}
                className="inline-flex items-center gap-2 rounded-md px-4 py-2 bg-[#ba181b] hover:bg-[#e5383b] text-white text-sm font-medium transition"
              >
                <RefreshCw className="w-4 h-4" />
                <span>Retry</span>
              </button>
              <Link
                href="/"
                className="inline-flex items-center gap-2 rounded-md px-4 py-2 bg-[#0b090a] hover:bg-[#660708] text-[#f5f3f4] text-sm font-medium transition"
              >
                <ArrowLeft className="w-4 h-4" />
                <span>Back to Home</span>
              </Link>
              <button
                type="button"
                onClick={() => setShowDiagnostics((v) => !v)}
                className="ml-auto inline-flex items-center gap-1.5 rounded-md px-3 py-2 text-xs text-[#b1a7a6] hover:text-white transition"
              >
                <Terminal className="w-3.5 h-3.5" />
                <span>Diagnostics</span>
              </button>
            </div>
            {showDiagnostics && diagnostics.length > 0 && (
              <pre className="max-h-48 overflow-auto rounded bg-[#0b090a] p-3 text-[11px] text-[#b1a7a6] font-mono">
                {diagnostics.join("\n")}
              </pre>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
