# Phase 8: the website

Checked on 2026-12-25 at its public address, <https://praveenchourasia01.github.io/mayfly/>.

## What passed

- All 17 pages answer with status 200, and an address that does not exist answers with 404.
- Opening the home page in a browser makes 9 requests, all to the site itself. It sets no cookie and writes nothing to the console. `site/tools/check.mjs` checks every built page for addresses of other sites before each deployment.
- The notice "Not independently audited" and the Tor trademark notice are on every page.
- Plain HTTP is redirected to HTTPS.

## Lighthouse at the public address

```text
PASS  /: performance 100, accessibility 100, best-practices 100, seo 92
PASS  /install/: performance 100, accessibility 100, best-practices 100, seo 92
PASS  /limits/: performance 100, accessibility 100, best-practices 100, seo 92
PASS  /docs/decisions/: performance 100, accessibility 100, best-practices 100, seo 92
```

The SEO score is below the target of 95. The only fault Lighthouse names is that the site's own policy stops it from fetching `robots.txt`. [Decision 47](../DECISIONS.md) explains why the policy stays.

## What the CI machine showed

The first deployment stopped, because Lighthouse gave the home page 88 and the decisions page 92 for performance.

- **Decisions page, a fault of the site.** The fonts arrived after the first paint and moved the text by 0.176 on the layout shift scale. The page now asks for the three fonts of the text first, and a font that still arrives late is not swapped in. The shift is gone.
- **Home page, a fault of the measurement.** The next change to the documents failed again, with 82. Six variants of the page, each without one part, were then measured five times each on four fresh machines. Only the very first measurement on each machine was slow, with 203, 802, 221 and 2045 ms of blocking time. The other 116 had 0 to 4 ms, whatever was left out. Chrome's first start on a new machine takes the processor time that Lighthouse charges to the page. The script now starts Chrome once before it measures, and prints what it left out. The required scores are the same.

While looking for the cause, the dots in the diagram were changed to move with `transform` in place of `left`, so the browser no longer lays out and paints the page for every frame. With a processor slowed down 14 to 20 times, rendering work fell from 372 to 49 ms.

## What waits for the release

The install commands need a published release. The site says "There is no release to install yet" until one exists, and offers no installer. The workflow **Public install** runs the commands from the site on clean Linux, Windows and macOS machines after each release.
