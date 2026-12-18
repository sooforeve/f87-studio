# F87 Studio

[简体中文](README.md) | English

[![CI](https://github.com/sooforeve/f87-studio/actions/workflows/ci.yml/badge.svg)](https://github.com/sooforeve/f87-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/sooforeve/f87-studio)](https://github.com/sooforeve/f87-studio/releases/latest)

An unofficial, open-source control center for the AULA F87 PRO keyboard, written in Rust with egui. It ships as a single portable executable and talks to the keyboard directly over Win32 HID — no vendor driver or background service required.

![Overview](docs/screenshots/overview.png)

## Features

- **Lighting effects**: 15 hardware effects with adjustable brightness, speed, color and side lighting.
- **Per-key lighting**: paint on an 87-key canvas and save the layout onboard.
- **Key mapping**: four layers — Default, FN1, FN2 and Tap — supporting remaps, combos, multimedia, mouse actions and macros.
- **Macro editor**: record and edit key presses and delays, then assign macros to remappable keys.
- **Music reactive lighting**: captures system audio and drives the lighting in real time.
- **Device settings**: debounce, backlight sleep, Tap layer switch and sensitivity, launch at startup and theme switching.
- **Profiles**: save, apply, import and export complete configurations.
- **Interface languages**: Simplified Chinese and English.

![Lighting](docs/screenshots/lighting.png)

## Download and usage

Download `F87-Studio-*-windows-x64.exe` from [Releases](https://github.com/sooforeve/f87-studio/releases/latest) and double-click to run.

- Requires Windows 10 / 11 x64. The executable is unsigned, so SmartScreen may show a warning on first launch.
- Quit the official driver software before using F87 Studio to avoid competing for the keyboard.
- USB wired mode is fully supported. On 2.4G wireless, key remapping and macros can be edited locally but must be written over USB.
- Settings and profiles are stored in `%LOCALAPPDATA%\F87Studio`.

## Build from source

You need Rust stable (MSVC toolchain) and Visual Studio Build Tools with the Windows SDK.

```powershell
git clone https://github.com/sooforeve/f87-studio.git
cd f87-studio
cargo build --release
.\target\release\f87-studio.exe
```

Alternatively, run `.\build.ps1` to build and copy the binary to `dist\F87 Studio.exe`. Run tests with `cargo test --release --locked`.

## Notes

F87 Studio focuses on local device configuration; firmware updates, cloud configuration and account features are not included. The Fn slot in the default layer is protected, and the app never sends a firmware reset command.

Issues and pull requests are welcome. For changes that write to the keyboard, please include the connection mode, firmware version and read-back results.

## Credits

Protocol research drew on these open-source projects; this project's code is an independent implementation:

- [marcoslor/Aula-F87-Controller](https://github.com/marcoslor/Aula-F87-Controller)
- [RadianceADM/aula-f87-control-rs](https://github.com/RadianceADM/aula-f87-control-rs)
- [ErenHarmandal/taktil](https://github.com/ErenHarmandal/taktil)
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB)

Device definitions and lighting labels were compiled from analysis of vendor configuration files. The app icon is an original asset created for this project (`assets/appico.ico`) and contains no vendor artwork.

F87 Studio is an unofficial community project and is not affiliated with AULA. AULA, F87 and other names and trademarks belong to their respective owners.

## License

[MIT](LICENSE)
