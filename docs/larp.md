# BadgeForge, LocalNitro and Account Larp

Three settings pages this fork adds, in a **Larp** group of their own in User
Settings. They are all client-side: they change what RustCord draws on this PC.
Nothing they do is sent to Discord, and nobody else can see any of it.

Before any of them does anything:

* the **installer** opens on the Terms of Service notice, and stops unless you
  press *I understand — install* (a silent `RustCordSetup.exe /S` prints it to
  stderr instead); and
* the pages themselves stay inert until the same notice is agreed to inside the
  app, which is remembered in `larp.json` and can be re-read from any of them.

RustCord is not Discord's client. Discord's Terms of Service don't allow clients
that aren't theirs, and Discord can disable an account for using one — RustCord
says the same thing about itself in its own README. These pages stack more of
the same kind of thing on top. Read the notice, and use your own account.

Everything lives in one file, `<config>/larp.json`, beside `accounts.json` — on Windows
that is `%APPDATA%\RustCord\RustCord\config\larp.json`. Delete it to start over; it holds
no token.
Delete it to be back where you started; no larp account has a token anywhere,
and the OS credential store is never touched for one.

---

## BadgeForge

Settings → Larp → **BadgeForge**.

Discord's badge list, with a switch on every entry. The list is the one RustCord
already reads for the "Your badges" window — `/users/@me/badges` — so each
badge's name, description, tier and **picture** are Discord's own, not a table of
guesses kept up to date by hand here. Search box at the top; earned badges sort
last and are marked *Earned already*, since they're on your profile anyway.

Switching one on adds it to the badge row on **your** profile, drawn by the same
code as an earned one: the same 20 px chip, the same "+N" overflow, the same
tooltip, the same tier artwork. Discord's list doesn't include something you want
(a retired badge, a tier only another account reached)? *Add one by hand* takes
its id and its badge icon hash or full `badge-icons/…` link.

**What it is not:** the badge isn't on your account. Discord's servers were never
told, so a browser, the official app, or anyone else's profile popout shows the
badges you actually earned. Which is the point of a larp, and the hard limit on
it: this cannot make a badge real, and it isn't meant to.

## LocalNitro

Settings → Larp → **LocalNitro**.

RustCord stops locking what Discord puts behind Nitro. There's a switch per
feature rather than one big one, so a part you don't want can be put back:
animated emoji, emoji from any server, stickers from any pack, the
4000-character box, the upload limit, banners and profile colours, profile
effects and frames, display name styles, animated avatars, HD Go Live and
camera, the soundboard, client themes, per-server profiles.

The gates are RustCord's own — the ones that decide whether the picker greys an
emoji out, whether Settings → Profiles opens its banner field, whether the
message box refuses at 2000, which resolutions Go Live offers. A master switch
off puts all of it back to exactly what your account really has.

**Where the server decides, the server decides.** These are client gates, so:

| Switch | What actually happens |
| --- | --- |
| Animated emoji, name styles, banners, effects, themes, client themes | Shown and settable, and **seen only by you**. Discord stores nothing, so nobody else's screen changes. |
| Emoji from any server, stickers | RustCord lets you put them in the box; the API refuses the message if your account has no Nitro. |
| 4000-character messages | The box stops counting down at 2000; the API answers for the limit on your account when you send. |
| Upload limit | RustCord accepts the file; the upload is stopped past your real limit. |
| HD Go Live and camera | The higher options are offered to pick; the voice server sends what it allows. |

It is not a subscription and nothing about it can be: Nitro is a payment, and a
program on your PC can't make one. What it does is stop *RustCord* from being
the thing that says no.

## Account Larp

Settings → Larp → **Account Larp**, and Discord's **Switch Accounts** list.

*Make a larp account* and you get an account that isn't real: a round profile
icon (Discord's default until you change it), a display name, a username,
pronouns, a bio, a banner, an accent colour, its own set of BadgeForge badges,
and whether it wears Nitro. Up to 12.

It joins Discord's "Switch Accounts" flyout and the "Manage Accounts" window
beside your saved logins, with a **larp** tag and deliberately no "…" menu —
it has no login, so there is nothing to log out of. Click it and:

* your **direct messages disappear** from the Home list (and with them the
  unread marks on that row), because they belong to the account you aren't
  pretending to be; and
* the app shows **its** name, picture, bio, pronouns, banner, accent colour and
  badge row where yours are — in the user panel, your profile card and the
  switcher — until you switch back.

Nothing is deleted or hidden from the store: your DMs, servers, messages and
settings are exactly where they were. Switching back restores them at once, and
so does switching to any real saved account. Your user ID is never faked — it is
what every unread count, message and cache entry in RustCord is keyed by, and
inventing one would untangle all of that rather than dress it up.

Because there is no token, a larp account can never log in, is never sent to
Discord, and is never in `Saved::all_logins` — `rustcord.exe --logout-all` has
nothing of it to remove.

---

## Where it all is

| File | |
| --- | --- |
| `apps/rustcord/src/larp.rs` | the state, its JSON file, and the questions the rest of the app asks it |
| `apps/rustcord/src/ui/larp.rs` | the three pages and the Terms of Service notice |
| `apps/rustcord/src/ui/badges.rs` | BadgeForge's badges inside Discord's own badge list |
| `apps/rustcord/src/ui/switch_accounts.rs` | larp accounts in the switcher |
| `apps/rustcord/src/app.rs` | `switch_account` (a larp switch is a costume, not a login) |
| `apps/setup/src/main.rs` | the installer's first page |

To check the Rust parses without a toolchain (this fork's CI has one, a sandbox
often doesn't):

```sh
python3 -m venv .venv-check && .venv-check/bin/pip install tree-sitter tree-sitter-rust
.venv-check/bin/python scripts/parse-check.py $(find apps crates/discord crates/rencord -name '*.rs')
```

It is a syntax check only — brace and statement level, not types. The real check is
`.github/workflows/larp-build.yml`, which runs `cargo check --workspace` on Windows and
Linux and posts every `rustc` error as a check annotation, then builds and tests the
Windows installer.

| | |
| --- | --- |
| `cargo check --workspace` | clean on Windows **and** Linux |
| `build-installer.cmd` | produced `RustCordSetup-…exe` (23.7 MB), uploaded as an artifact |
| `cargo test --locked --workspace` | passes |
| upstream Linux, macOS, Windows workflows | pass |

## Building it

RustCord's own instructions still apply (see the README's Quick Start), for
Windows, Linux and macOS. For Android the fork has `.github/workflows/android.yml`,
which cross-compiles the crate for `aarch64-linux-android` with the runner's NDK and
publishes an APK — locally it is `cargo build -p rustcord --lib --target
aarch64-linux-android` after pointing that target at an NDK, and
[`android.md`](android.md) says what an APK does and does not give you yet.

## License

Upstream RustCord, its PolyForm Noncommercial License 1.0.0 and its required
notice — *Copyright (c) 2026 VRonGitHub* — are kept in full in
[`LICENSE`](../LICENSE), with the upstream commit history intact. Noncommercial
use only, and the attribution stays attached to every copy you pass on.
