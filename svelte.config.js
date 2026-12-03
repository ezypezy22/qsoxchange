// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { readFileSync } from "node:fs";

// The app's version, as SvelteKit's version name. Left to itself SvelteKit uses the time the
// config is read, and when that's read twice in one build the page and its code each get their
// own, so the page can't start (a blank window).
const version = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")).version;

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      fallback: "index.html",
    }),
    version: { name: version },
  },
};

export default config;
