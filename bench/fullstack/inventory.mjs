// Environment-independent app identities shared by legacy and workload registries.
// Labels name the adapter; build and runtime versions belong in per-round evidence.
// `pages: false` is JSON-only; matched flags/images retain their legacy tier meaning.
// `matched: true` apps start with PROFILE=matched. Next.js fixes config at build
// time and uses matchedImage, built with --build-arg PROFILE=matched. In that tier
// `matchedJson: false` leaves JSON phases to the separate aspnet-aot app.
const catalog = {
  corten: { image: "cb-corten", port: 18410, label: "Corten (Rust, html! views)", matched: true },
  nextjs: { image: "cb-nextjs", port: 18411, label: "Next.js (App Router, RSC)", matched: true, matchedImage: "cb-nextjs-matched" },
  "tanstack-start": { image: "cb-tanstack-start", port: 18412, label: "TanStack Start (React, Nitro)" },
  sveltekit: { image: "cb-sveltekit", port: 18413, label: "SvelteKit (Svelte, adapter-node)" },
  "react-router": { image: "cb-react-router", port: 18414, label: "React Router + Express" },
  leptos: { image: "cb-leptos", port: 18415, label: "Leptos (Rust, SSR + WASM hydration)", matched: true },
  django: { image: "cb-django", port: 18416, label: "Django (Python, gunicorn, htmx)" },
  rails: { image: "cb-rails", port: 18417, label: "Rails (Ruby, Puma, YJIT, Turbo)" },
  laravel: { image: "cb-laravel", port: 18418, label: "Laravel (PHP, Octane on FrankenPHP, Livewire)" },
  aspnet: { image: "cb-aspnet", port: 18419, label: "ASP.NET Core Razor Pages (C#, Kestrel, htmx)", matched: true, matchedJson: false },
  spring: { image: "cb-spring", port: 18420, label: "Spring Boot (Java, Thymeleaf, htmx)" },
  phoenix: { image: "cb-phoenix", port: 18421, label: "Phoenix LiveView (Elixir)" },
  astro: { image: "cb-astro", port: 18422, label: "Astro (Node adapter, client router)" },
  nuxt: { image: "cb-nuxt", port: 18423, label: "Nuxt (Vue, Nitro)" },
  topcoat: { image: "cb-topcoat", port: 18424, label: "Topcoat (Rust, view! components, shards)", matched: true },
  "axum-maud": { image: "cb-axum-maud", port: 18427, label: "axum + Maud (Rust, htmx)", matched: true },
  gin: { image: "cb-gin", port: 18425, label: "Gin (Go, templ, htmx)" },
  drogon: { image: "cb-drogon", port: 18426, label: "Drogon (C++, CSP views, htmx)" },
  fastapi: { image: "cb-fastapi", port: 18429, label: "FastAPI (Python, uvicorn, Jinja2, htmx)", matched: true },
  express: { image: "cb-express", port: 18430, label: "Express (Node, EJS, htmx)", matched: true },
  "aspnet-aot": { image: "cb-aspnet-aot", port: 18428, label: "ASP.NET Core minimal API, native AOT (C#, JSON only)", pages: false, matched: true },
};
Object.values(catalog).forEach(Object.freeze);
export const allApps = Object.freeze(catalog);

// Native ports for individual workload groups, not historical fullstack apps.
export const catalogPeers = Object.freeze({ proa: Object.freeze({ label: "Proa (Rust, compiled SSR on axum)", port: 18431, image: "cb-proa" }) });
export const jsonPeers = Object.freeze({ ntex: Object.freeze({ label: "ntex (Rust, native JSON)", port: 18432, image: "cb-ntex", pages: false }) });
