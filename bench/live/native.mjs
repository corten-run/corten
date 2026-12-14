import { selectedApps } from "../workloads/registry.mjs";
import { createLiveWorkload } from "../workloads/live.mjs";
import assert from "node:assert/strict";

export const scenarios = (group) => group === "live-delivery" ? ["normal", "slow-reader"]
  : ["normal", "disconnect", "missed-updates", "expired-cursor", "gap", "slow-reader"];

export const nativePorts = Object.freeze({
  express: { directory: "express", transport: "Express response SSE / browser EventSource", image: "cb-parity-live-express" },
  aspnet: { directory: "aspnet", transport: "TypedResults.ServerSentEvents / bounded Channel / browser EventSource", image: "cb-parity-live-aspnet" },
  gin: { directory: "gin", transport: "Gin SSEvent / bounded Go channel / browser EventSource", image: "cb-parity-live-gin" },
  rails: { directory: "rails", transport: "Rails Turbo keyed DOM / Action Cable / bounded acknowledged reader queues",
    image: "cb-parity-live-rails", wire: "rails-action-cable", wireModule: "./apps/rails/wire.mjs" },
  phoenix: { directory: "phoenix", transport: "Phoenix LiveView keyed DOM / native Channels / bounded acknowledged reader queues",
    image: "cb-parity-live-phoenix", wire: "phoenix-liveview", wireModule: "./apps/phoenix/wire.mjs" },
  laravel: { directory: "laravel", transport: "Laravel Livewire native actions and Blade morphs / Echo Pusher Reverb / bounded acknowledged reader queues",
    image: "cb-parity-live-laravel", wire: "laravel-livewire", wireModule: "./apps/laravel/wire.mjs",
    topology: "FrankenPHP Octane two workers and Reverb; file cache and native broker HTTP; no shared renderer", buildTimeoutMs: 900000 },
  drogon: { directory: "drogon", transport: "Drogon WebSocketController / bounded acknowledged reader queues / browser WebSocket",
    image: "cb-parity-live-drogon", wire: "drogon-live", wireModule: "./apps/drogon/wire.mjs" },
  leptos: { directory: "leptos", transport: "Leptos hydrated keyed For / Axum SSE / Tokio bounded mpsc",
    image: "cb-parity-live-leptos", wire: "leptos-axum-sse", wireModule: "./apps/leptos/wire.mjs", buildTimeoutMs: 1200000 },
  topcoat: { directory: "topcoat", transport: "Topcoat native keyed components / live! and emit! / runtime WebSocket",
    image: "cb-parity-live-topcoat", wire: "topcoat-live", wireModule: "./apps/topcoat/wire.mjs", buildTimeoutMs: 900000 },
  corten: { directory: "corten", transport: "corten_feed::Feed / native subscribe() and keyed views / browser EventSource", image: "cb-parity-live-corten",
    wire: "corten-feed", rootContext: true, dockerfile: "Dockerfile.parity", buildTimeoutMs: 1200000 },
});

export function inventory(group) {
  return selectedApps(group).map((app) => ({ app, ...nativePorts[app],
    implementation: nativePorts[app] ? "implemented" : "not-implemented",
    reason: nativePorts[app] ? "Native application port; qualification requires every scenario's browser evidence"
      : `Missing ${app} native keyed browser application, bounded queue/history instrumentation and recovery port under bench/live/apps; historical transport-only code is not parity`,
  }));
}

export function workloadFor(profile = "bounded") {
  if (!["bounded", "native-feed"].includes(profile)) throw new Error(`unknown live profile: ${profile}`);
  return createLiveWorkload({ seed: 17, rowCount: 5, eventCount: profile === "native-feed" ? 1044 : 24 });
}

export const settingsFor = (group, scenario, profile = "bounded") => ({
  group, scenario, queueLimit: profile === "native-feed" ? 1024 : 2, historyLimit: profile === "native-feed" ? 1025 : 4, slowOutcome: "resnapshot",
  maxRecoveryMs: 10000, maxCleanupMs: 5000, cleanupObservationMs: 150,
  maxSlowMs: 10000, maxPublishLagMs: 5000,
});
