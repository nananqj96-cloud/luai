# The Discord Rohie website

`index.html` plus `assets/` — one page, no framework, no build step. Open it
directly or drop the folder on any static host.

    python3 -m http.server -d site 8080

## Deploy it

* **Cloudflare Pages** — create a project, point its output directory at `site`,
  no build command. (The registry already lives in a separate Pages project:
  `server/pages`.)
* **GitHub Pages** — publish `site/` from this branch, or copy it to `docs/`.
* **Vercel / Netlify** — import the repo, set the directory to `site`, framework
  "None".

## What has to stay true

The download link, the version in its filename, and the size are written by hand
in two places (header button and the final call to action). When the installer
version changes, change those — `grep -rn "0.4.48" site/index.html`.

Everything else on the page is a claim the code backs: per-profile cosmetics come
from `worn_look` / `look_mut` in `apps/rustcord/src/larp.rs`, the join date from
`Look.since`, Reply For Me from `rfm_tab` in `apps/rustcord/src/ui/fake.rs`, and
the "nothing becomes real" section from `docs/larp.md`. Don't add a feature to the
page before it exists in a build someone can download.

`assets/` holds the icon and the screenshots copied out of `docs/screenshots/`, so
re-copy them after changing how the app looks.
