import { REPOSITORY, local } from "./links";

export const GUIDES: Record<string, { title: string; about: string }> = {
  architecture: { title: "Architecture", about: "The two machines, the private link, the images and the program on your computer." },
  "threat-model": { title: "Threat model", about: "What Mayfly protects, from whom, and where that ends." },
  limitations: { title: "Limitations", about: "Everything known to be unsolved, and what to do about it." },
  "self-review": { title: "Self-review", about: "What the author found while attacking Mayfly before the first release. Not an audit." },
  testing: { title: "Testing", about: "The tests behind each claim, where they run and how to run them yourself." },
  performance: { title: "Performance", about: "Measured start, burn, idle and download figures, and how they were taken." },
  decisions: { title: "Decisions", about: "Why things are the way they are, including what was tried and failed." },
  pins: { title: "Pinned sources", about: "The exact upstream versions that go into a release." },
  releasing: { title: "Releasing", about: "How a release is built, approved and signed, and how security updates are noticed." },
  design: { title: "Design", about: "The colours, type and voice shared by the terminal, the desktop and this site." },
};

const SHOWN: Record<string, string> = {
  "CHANGELOG.md": "changelog/",
};

function target(link: string): string {
  const [file = "", anchor] = link.split("#");
  const end = anchor ? `#${anchor}` : "";
  const name = file.replace(/^(\.\.\/)?(docs\/)?/, "");
  const guide = name.replace(/\.md$/, "").toLowerCase();
  if (GUIDES[guide] && !file.startsWith("../")) {
    return local(`docs/${guide}/`) + end;
  }
  const page = SHOWN[name];
  if (page) {
    return local(page) + end;
  }
  const place = file.startsWith("../") ? file.slice(3) : `docs/${name}`;
  return `${REPOSITORY}/blob/main/${place}${end}`;
}

export function onThisSite(html: string): string {
  return html
    .replace(/href="(?!https?:|mailto:|#|\/)([^"]+)"/g, (_, link: string) => `href="${target(link)}"`)
    .replaceAll("<table>", '<div class="scroll" tabindex="0" role="region" aria-label="Table"><table>')
    .replaceAll("</table>", "</table></div>")
    .replaceAll("<pre>", '<pre tabindex="0">');
}

export function withoutTitle(html: string): string {
  return html.replace(/<h1[^>]*>.*?<\/h1>/s, "");
}
