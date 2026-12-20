# Discord Rohie — Windows installer

A build of this fork of [RustCord](https://github.com/VRonGitHub/RustCord), calling itself **Discord Rohie**, produced by
`.github/workflows/larp-build.yml` on GitHub's Windows runners and replaced on every push.

**Unofficial, and not made or endorsed by Discord.** Third-party clients are against Discord's
Terms of Service and an account can be flagged for using one. The installer opens on that notice
and will not continue until you accept it, and the three pages below stay inert until you accept
it again inside the app.

## What this fork adds

A **Larp** group in User Settings, with three pages. All of it is client-side — nothing is sent to
Discord, so nobody else sees any of it.

- **BadgeForge** — Discord's own badge list, a switch on every entry, previewed with Discord's
  artwork, worn on your profile.
- **LocalNitro** — one switch per Nitro feature, opening RustCord's own gates. Where a feature
  needs the API to agree (a 4000-character message, a 500 MB upload, anything another person
  could see), Discord still answers for the account you really have.
- **Account Larp** — accounts that aren't logins: Discord-default icon, name, username, pronouns,
  bio, banner, accent colour and its own badges. They appear in Discord's *Switch Accounts* list
  beside your saved logins, and clicking one hides your DMs and swaps the profile until you switch
  back.

[docs/larp.md](../blob/main/docs/larp.md) has the details and the per-feature limits.

## Install

`RustCordSetup-<version>.exe` — Windows 10/11, x86_64. Run it, read the notice, choose
*I understand — install*. It registers in *Settings → Apps* like any other program and removes
itself with its own uninstaller.

`RustCordSetup-<version>.exe.sha256` is its checksum. Compare it with

```powershell
Get-FileHash .\RustCordSetup-*.exe -Algorithm SHA256
```

Silently, as a script or winget would:

```
RustCordSetup-<version>.exe /S --no-desktop --no-auto-update
```

A silent run prints the Terms of Service notice to stderr before it installs.

## How this file was checked

Not by a person clicking through it — by CI, on every push:

| check | |
| --- | --- |
| `cargo check --workspace` | clean on Windows **and** Linux |
| release build | `rustcord.exe`, `rustcord-uninstall.exe`, the installer |
| `dumpbin /dependents` | needs no `vcruntime`/`msvcp`/`concrt`: runs on a fresh Windows |
| path hygiene | no build-machine paths baked into the binaries |
| **silent install, then uninstall** | the files appear, and *Installed apps* is clean afterwards |
| `cargo test --locked --workspace` | passes |

**An Android build is now attempted on every push**, and when it gets through it is
attached here as `DiscordRohie-android-arm64.apk`:
`.github/workflows/android.yml` cross-compiles for `aarch64-linux-android` with the
runner's NDK and packages it with `cargo-apk`. Be clear about what that file is —
debug-signed, never run on a device by anyone here, no voice, and the desktop layout on a small screen. It signs in
with a pasted token rather than Discord's page (the phone has no way to show that page),
and it keeps that token in its own folder, so a restart does not ask again. It is the port's first step made
visible, not a phone app: [docs/android.md](../blob/main/docs/android.md) says exactly
what is done and what is missing.

## Licence

Upstream RustCord's source, its **PolyForm Noncommercial License 1.0.0** and its required notice
— *Copyright (c) 2026 VRonGitHub* — are all kept. This build is for personal, non-commercial use.
