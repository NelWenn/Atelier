<p align="center">
  <img src="assets/readme/banner.png" alt="Atelier: a floating, fully customisable taskbar for Windows 11" width="100%">
</p>

<p align="center">
  <a href="https://github.com/NelWenn/Atelier/releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/NelWenn/Atelier?label=download&style=flat-square&color=FF8A5C"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows%2011-x64%20%7C%20ARM64-0078D4?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/native-Rust-DEA584?style=flat-square">
  <img alt="Status" src="https://img.shields.io/badge/status-in%20development-orange?style=flat-square">
</p>

**Atelier** is a Windows 11 shell customiser written in native Rust. It replaces the taskbar with a floating bar that you can shape, colour and fill with widgets, and tune every detail from a live settings app.

> **Work in progress.** Atelier is in active development. New features will keep landing over time, and things may still change between versions.

## Highlights

- **A floating taskbar** on any screen edge, with real glass: transparency, frost, saturation, borders, themes, accent colours and gradients.
- **Widgets you arrange** by drag and drop: music player (Spotify and YouTube), system usage, sound, battery, network, weather, Pomodoro, world clock, folders, search, notifications and more.
- **Folders like a dock**: fan or grid stacks of your latest files, drag files straight out, Windows' own right-click menu.
- **Live settings**: a 1:1 preview over your own wallpaper, and nothing changes until you save (or turn on instant save).
- **Light by design**: Win32, Direct2D and Windows.UI.Composition, no web view, close to zero CPU at rest.

<p align="center">
  <img src="assets/readme/features.png" alt="Any edge, any look · Widgets you arrange · Live settings" width="100%">
</p>

## Install

Download **Atelier-Setup** from the [latest release](https://github.com/NelWenn/Atelier/releases/latest) and run it. One installer covers x64 and ARM64 PCs running Windows 11, no admin rights needed.

Atelier replaces the Windows taskbar while it runs. Right-click an empty spot of the bar for **Atelier settings** or **Quit Atelier**: quitting brings the Windows taskbar back, and **Atelier** in the Start menu starts it again.

The installer isn't code-signed yet, so SmartScreen may warn you: choose **More info → Run anyway** (with Smart App Control on, Windows blocks unsigned apps outright). Atelier can be removed at any time from **Settings → Apps → Installed apps**.

## Build from source

```sh
cargo build --release
```

On Windows with the MSVC toolchain. From macOS or Linux, [cargo-xwin](https://github.com/rust-cross/cargo-xwin) cross-compiles: `cargo xwin build --release --target x86_64-pc-windows-msvc`, and `scripts/dev.sh release` builds both architectures and the installer.

## Ideas welcome

Have an idea for a widget or a feature? [Open an issue](https://github.com/NelWenn/Atelier/issues/new/choose) and describe it: suggestions shape what comes next.

## License

Atelier is free software, licensed under the [GNU General Public License v3.0](LICENSE).

## Built with AI

In the spirit of transparency: Atelier is designed, directed and tested by me, and built with the help of AI. Most of the code and the interface were written with Claude (Anthropic) under my direction, and the alert sounds were generated with Higgsfield.

<sub>Atelier is an independent project, not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation.</sub>
