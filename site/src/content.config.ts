import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";

const guides = defineCollection({
  loader: glob({ base: "../docs", pattern: "*.md", generateId: ({ entry }) => entry.replace(/\.md$/, "").toLowerCase() }),
});
const root = defineCollection({
  loader: glob({ base: "..", pattern: ["CHANGELOG.md", "SECURITY.md", "CONTRIBUTING.md"], generateId: ({ entry }) => entry.replace(/\.md$/, "").toLowerCase() }),
});

export const collections = { guides, root };
