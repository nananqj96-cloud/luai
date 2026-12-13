# Workflows parked here

This fork builds **Windows and Android only**, as asked, so the workflows that
came with the imported RustCord tree are moved out of `.github/workflows/` — GitHub
only runs files in that directory, so these are inert rather than deleted.

| file | what it was |
| --- | --- |
| `windows.yml` | upstream's Windows build. Its installer checks (no Visual C++ Redistributable needed, no build-PC paths, silent install and uninstall round-trip) were **copied into** `.github/workflows/larp-build.yml`, so the one Windows pipeline does all of it. |
| `linux.yml` | Linux build |
| `macos.yml` | macOS build |
| `package-managers.yml` | upstream's scoop/winget publish; needs the maintainer's secrets |

To rearm any of them, `git mv` it back to `.github/workflows/`.
