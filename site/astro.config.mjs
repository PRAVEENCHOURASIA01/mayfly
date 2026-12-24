import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://praveenchourasia01.github.io",
  base: "/mayfly",
  trailingSlash: "always",
  devToolbar: { enabled: false },
  build: { inlineStylesheets: "never" },
  vite: { build: { assetsInlineLimit: 0 } },
  markdown: { syntaxHighlight: false },
});
