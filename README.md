# F87 Studio

简体中文 | [English](README_EN.md)

[![CI](https://github.com/sooforeve/f87-studio/actions/workflows/ci.yml/badge.svg)](https://github.com/sooforeve/f87-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/sooforeve/f87-studio)](https://github.com/sooforeve/f87-studio/releases/latest)

AULA F87 PRO 的非官方开源控制中心，使用 Rust + egui 编写。单文件、免安装，通过 Win32 HID 直接与键盘通信，无需厂商驱动或后台服务。

*An unofficial, native Rust control center for the AULA F87 PRO on Windows.*

![概览](docs/screenshots/overview.png)

## 功能

- **灯光效果**：15 种硬件灯效，可调亮度、速度、颜色与侧灯。
- **逐键灯效**：87 键画布，自由涂色并写入板载。
- **按键映射**：默认 / FN1 / FN2 / Tap 四层，支持改键、组合键、多媒体、鼠标与宏。
- **宏编辑**：录制和编辑按键、延时，可指派到任意可改按键。
- **音乐律动**：采集系统音频，随节奏实时驱动键盘灯光。
- **设备设置**：去抖、背光休眠、Tap 层开关与灵敏度、开机自启、主题切换。
- **配置档案**：保存、应用、导入与导出整套配置。
- **界面语言**：简体中文 / English。

![灯光效果](docs/screenshots/lighting.png)

## 下载与使用

前往 [Releases](https://github.com/sooforeve/f87-studio/releases/latest) 下载 `F87-Studio-*-windows-x64.exe`，双击即可运行。

- 支持 Windows 10 / 11 x64；程序未签名，首次运行可能出现 SmartScreen 提示。
- 使用前请退出官方驱动客户端，避免双方争抢键盘。
- USB 有线模式功能完整；2.4G 无线模式下的改键与宏仅支持本地编辑，写入请使用 USB 数据线。
- 设置与档案保存在 `%LOCALAPPDATA%\F87Studio`。

## 从源码构建

需要 Rust stable（MSVC 工具链）以及 Visual Studio Build Tools（含 Windows SDK）。

```powershell
git clone https://github.com/sooforeve/f87-studio.git
cd f87-studio
cargo build --release
.\target\release\f87-studio.exe
```

也可以运行 `.\build.ps1`，构建并复制到 `dist\F87 Studio.exe`。运行测试：`cargo test --release --locked`。

## 说明

本项目目前主要覆盖本地设备配置：固件更新、云端配置与账号中心不包含在内。默认层 Fn 槽受保护，程序也不会发送固件复位指令。

欢迎提交 Issue 和 Pull Request；涉及硬件写入的改动，请附上连接方式、固件版本与回读结果。

## 致谢

协议研究参考了以下开源项目，本项目的代码为独立实现：

- [marcoslor/Aula-F87-Controller](https://github.com/marcoslor/Aula-F87-Controller)
- [RadianceADM/aula-f87-control-rs](https://github.com/RadianceADM/aula-f87-control-rs)
- [ErenHarmandal/taktil](https://github.com/ErenHarmandal/taktil)
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB)

设备定义与灯效文案依据对厂商配置文件的分析整理；应用图标为本项目自绘（`assets/appico.ico`），不含厂商美术资源。

本项目与 AULA 官方无关，AULA、F87 等名称与商标归其权利人所有。

## 许可

[MIT](LICENSE)
