export default defineNuxtConfig({
  compatibilityDate: "2026-10-01",
  css: ["~/style.css", "~/components.css"],
  devtools: { enabled: false },
  // This fixed SSR recipe does not discover new deployments or prerendered payloads.
  experimental: { appManifest: false },
  app: { head: { title: "Card Market", meta: [{ name: "viewport", content: "width=device-width, initial-scale=1" }], htmlAttrs: { lang: "en" } } },
});
