# Fullstack Browser

Run from the repository root with Docker, `npm ci` and `npx playwright install chromium`.
Pull the pinned Node image for the numeric API first (the [remote runner](../REMOTE.md)
does this automatically).

```sh
docker pull node:26.15.0-trixie-slim@sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818
node bench/fullstack-browser/run.mjs w1 --build --out bench/fullstack-browser/work/w1
```

Use a new output directory. The runner builds the ten [registered apps](../workloads/README.md)
from Git HEAD and uses a fresh container and Chromium context for each case. SvelteKit
needs port 8080 on loopback for its configured origin. Each app gets 24 cases: fixture
or HTTP API, en-US/fr-FR/de-DE, desktop (1440x1000) or mobile (390x844) viewport,
and JavaScript enabled or disabled. In no-JavaScript cases, script requests blocked by the
browser's CSP are expected and ignored; other request failures and all HTTP errors still fail.

Follow a related item, filter and sort listings, show all offers, reset, submit a valid
alert and two invalid ones, open a missing item, return to the first item and follow Home.
Check the actual localized page after each action. A missing item must return 404 with
a visible error and no record. Invalid forms may return 400 or 422 with the expected
message. Page errors and unexpected same-origin request failures fail the case.

`summary.json` records the build commit, Chromium's version and each case's outcome. Only a complete
pass exits zero. For a diagnostic subset append, for example,
`--apps corten,astro --cases fixture-en-US-desktop-js,api-fr-FR-mobile-no-js`.
Unselected cells are unsupported. Selected cells stay `not-run` until their journey runs.
A subset cannot qualify. This is a
functional check, not a performance ranking. Run `npm run check:groups:evidence:browser`
for a local Chromium smoke without Docker.
