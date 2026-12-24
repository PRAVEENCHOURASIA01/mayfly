export const REPOSITORY = "https://github.com/PRAVEENCHOURASIA01/mayfly";
export const SITE = "https://praveenchourasia01.github.io/mayfly";

export const PAGES = [
  { path: "", label: "Mayfly" },
  { path: "how-it-works/", label: "How it works" },
  { path: "limits/", label: "Limits" },
  { path: "install/", label: "Install" },
  { path: "docs/", label: "Docs" },
  { path: "changelog/", label: "Changelog" },
];

export function local(path: string): string {
  return `${import.meta.env.BASE_URL.replace(/\/$/, "")}/${path}`;
}
