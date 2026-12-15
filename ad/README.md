# The 60-second ad, made with HyperFrames

HyperFrames is HeyGen's open-source framework (Apache 2.0) for **HTML → video**:
the renderer loads the page in headless Chrome, *seeks* it to each frame's time,
screenshots it, and hands the frames to FFmpeg. It is not a text-to-video model —
every pixel here comes from this folder, and the same file always produces the
same video.

So this is authored the way the framework wants: one paused GSAP timeline, no
clock, no randomness, no network.

## Watch it

```bash
cd ad/promo
npx hyperframes preview      # the studio, with a timeline you can scrub
```

## Render the MP4

Needs **Node 22+** and **FFmpeg** on the PATH (`winget install Gyan.FFmpeg`).

```bash
cd ad/promo
npx hyperframes check        # lint + runtime + layout gate, in headless Chrome
npx hyperframes render       # -> ad/promo/out/promo.mp4, 1920x1080 30fps
```

If the render complains about the browser, install it once:

```bash
npx puppeteer browsers install chrome
```

## The cut

| Time | On screen | Why it's there |
| ---- | --------- | -------------- |
| 0.0–4.6 | "your discord larp client **doesn't let you** switch larp accounts." → "**we do.**" | The whole pitch, in the first four seconds, struck through as it's said. |
| 4.6–13.2 | three rival windows: one account, a $9.99 badge, an Electron tab — crossed out, swept off | The diss. Generic on purpose: no product is named, so nobody can claim the ad lies about someone. |
| 13.2–24.2 | the **real** client (`docs/screenshots/chat.png`) with a visible cursor: click the account panel, the switcher opens, a larp account is picked, the corner of the window changes identity, back again | The feature the rivals don't have, shown being used rather than described. |
| 24.2–33.5 | three profile cards. Accessories fly onto one and only one; the third stays empty: *"nothing until you set it"* | The per-profile cosmetics rule, which is the thing that used to be wrong. |
| 33.5–44.0 | fake people in the DM list; a reply types itself; the gold line lands: **"I am Rohie ai developed by Arena.ai and Foxxy."** | Fake conversations and Reply For Me — and the disclosure is part of the joke, not a footnote. |
| 44.0–51.0 | "do you think it's paid?" → **FUCK NO** → "open source and free." | The punchline. |
| 51.0–60.0 | the Terms of Service notice, the risk, the bug-report address, the repo | Nobody downloads an unofficial Discord client without being told what it can cost them. |

Silent, on purpose: the timing is the thing being signed off, and music goes in
once the cut stops moving. When you want it, drop an mp3 in `assets/` and add it
as a clip on track 8 (`data-start="0" data-duration="60" data-track-index="8"`)
and re-render.

## What is deliberately not here

- **No 3D.** Only translate, scale, opacity, blur and clip-path. Nothing has a
  perspective transform, so nothing looks like a stock After Effects template.
- **No fake footage.** The one real screenshot in the piece is the one real
  screenshot in the app; the account switcher drawn on top of it is drawn from
  the app's own colours and sizes (`apps/rustcord/src/ui/sidebar.rs`,
  `apps/rustcord/src/ui/larp.rs`).
- **No named competitor.** "your discord larp client" is the target.
- **No claims the build doesn't keep.** Every line maps to a shipped page:
  Account Larp, BadgeForge, LocalNitro, FakeConvos, Reply For Me, ClientFlood.

## Files

- `index.html` — the composition: markup, CSS, and the timeline in one file.
- `gsap.min.js` — vendored (v3.x) so the renderer never touches the network.
- `assets/gui.png` — the real app, from `docs/screenshots/chat.png`.
- `assets/logo.png` — `apps/rustcord/assets/rohie-icon.png`.
- `hyperframes.json` — the project's own config (canvas, asset paths).

`npx hyperframes lint` reports 0 errors. It also suggests splitting each scene
into `compositions/scene-*.html` and mounting them with `data-composition-src`;
that's a fine next step once the cut is locked, and it doesn't change what
renders.
