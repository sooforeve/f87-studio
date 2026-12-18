# F87 Studio — AULA F87 PRO 原生 Rust 控制中心

[![CI](https://github.com/sofreVe/f87-studio/actions/workflows/ci.yml/badge.svg)](https://github.com/sofreVe/f87-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/sofreVe/f87-studio)](https://github.com/sofreVe/f87-studio/releases/latest)

用 Rust 重写的 AULA F87 PRO 键盘驱动软件（对应 OEM 的 `OemDrv.exe` v2.1 / 固件 `0x24`）。
单文件原生 Windows 程序，无 WebView、无内核驱动、无厂商后台服务，直接通过 Win32 HID API 与键盘通信。

> **English (short):** F87 Studio is an unofficial, native Rust (egui) control center for the AULA F87 PRO mechanical keyboard on Windows. It talks to the keyboard directly over Win32 HID for lighting, per-key colors, key remapping, macros, music-reactive lighting and device settings. Ships as a single portable executable with no vendor driver or background service. MIT licensed.

![概览](docs/screenshots/overview.png)

![灯光效果](docs/screenshots/lighting.png)

## 功能对照

| 模块 | 实现内容 | USB 有线 | 2.4G 无线 |
|---|---|---|---|
| 设备发现 | 自动识别 `258A:010C`（线）与 `3554:FA09`（接收器），热插拔探测，电池电量/充电状态，型号与固件显示 | ✅ | ✅ |
| 灯光效果 | 关闭 + 14 种硬件灯效（按 OEM `KB.ini` 的 `LedOpt`/`LedMask` 映射，含隐藏灯效说明）、亮度 0–4、速度 0–4、单色/混彩、七色板 + 任意色 | ✅ | ✅ |
| 逐键灯效 | 87 键画布，左键涂色、右键擦除、拖动连涂、全填/全清；写入 `3×126` 平面映射并切到自定义灯效 | ✅ | ✅ |
| 按键映射 | 4 层（默认 / FN1 / FN2 / Tap）；按键/组合、多媒体、鼠标、宏、灯光控制、系统、禁用；按键捕获；撤销；出厂默认层；Fn 键保护 | ✅ | 仅本地编辑 |
| 宏编辑 | 录制（按下/抬起 + 延时）、手工加键、延时编辑、删除、重命名；OEM 4 KiB 宏缓冲格式 | ✅ | 仅本地编辑 |
| 音乐律动 | WASAPI 环回采集默认扬声器 → Hann 窗 FFT → 11 频段 → 逐键实时帧；4 种风格，低音/人声/节拍跟随，灵敏度与亮度 | ✅ | ✅ |
| 设备设置 | 按键去抖 1–5 ms、背光休眠（常亮/1–20 分钟）、Tap 层开关与灵敏度（配置块字节 22）、快捷键参考 | ✅ | ✅ |
| 配置档案 | 本地档案保存/应用/删除，JSON 导出/导入，整套配置一键下发 | ✅ | 可写部分 |
| 系统集成 | 简体中文 / English、开机自启（HKCU Run）、单实例、深色标题栏、自绘图标（exe 资源 + 窗口/任务栏） | ✅ | — |

![按键映射](docs/screenshots/keymap.png)

## 构建与运行

需要 Rust（stable，MSVC 工具链）与 Visual Studio Build Tools（链接器 / Windows SDK / `rc.exe`，用于编译图标资源）。
也可以直接到 [Releases](https://github.com/sofreVe/f87-studio/releases/latest) 下载预编译的 Windows x64 单文件程序（未签名）。

```powershell
git clone https://github.com/sofreVe/f87-studio.git
cd f87-studio
cargo build --release
.\target\release\f87-studio.exe
# 或一键构建并复制到 dist\F87 Studio.exe
.\build.ps1
```

- 首次启动会把数据目录建在 `%LOCALAPPDATA%\F87Studio`。
- 运行前请退出官方驱动客户端，两个程序同时驱动键盘会互相争抢 HID 接口。
- 无线模式下若收不到回复，按一下键盘任意键唤醒后点「刷新设备」。

### 分发给他人

- 使用方不需要安装 Rust 或 Visual Studio，直接双击 `dist\F87 Studio.exe` 即可（单文件，图标与界面资源已内嵌）。
- 项目 `.cargo/config.toml` 启用了 `+crt-static`，MSVC 运行库已静态链接；exe 只依赖 Windows 10/11 x64 自带的系统 DLL（`hid.dll`、`setupapi.dll`、`dwmapi.dll`、`opengl32.dll` 等）。
- 对方系统需为 64 位 Windows 10/11；显卡驱动需支持 OpenGL（常规机器均满足）。
- 配置、档案保存在各自的 `%LOCALAPPDATA%\F87Studio`，不随 exe 携带。

## 页面说明

- **概览**：设备状态、当前灯效、电量、实时键盘预览与快捷入口。
- **灯光效果**：选灯效后约 0.3 秒自动写入（读-改-写，先校验配置块再回读）；右侧可调亮度、速度、颜色、混彩与侧灯。
- **逐键灯效**：在 87 键画布上作画，点「写入键盘」保存到板载。
- **按键映射**：点键盘选键 → 右侧选功能类型并设置参数；支持「捕获按键」（可配合修饰键录组合）；「写入本层」把 128×u32 的层写入键盘并回读校验。
- **宏编辑**：左侧列表新建/选择，右侧录制或编辑步骤，写入 4096 字节宏缓冲；在「按键映射」里把宏指派给某个键。
- **音乐律动**：开始后向键盘发送临时实时帧（不保存）；停止约 1 秒后键盘自动恢复原灯效。
- **配置档案**：保存当前整套配置；应用、导出/导入 JSON。
- **设备设置**：去抖、休眠、Tap 层开关与灵敏度（0=关闭，1–127，`config[22]`）、开机自启、语言、恢复默认；外观主题支持 深色 / 浅色 / 跟随系统（读取 Windows「应用模式」并实时跟随，标题栏同步切换）。
- **关于**：协议摘要、HID 诊断、架构与致谢。

![音乐律动](docs/screenshots/music.png)

## 架构

```
src/
  main.rs            启动、单实例、加载设置与缓存、启动设备工作者
  app.rs             App 状态机、事件泵、侧栏、灯效防抖写入、按键捕获、Toast/确认框
  model.rs           配置块/色板/逐键平面/按键层/宏 的纯函数编解码与校验（含单元测试）
  data.rs            由 OEM Dev/kb/F87PRO/KB.ini 生成的 87 键定义（坐标、LED、VK、FN1）
  audio_layout.rs    由 OEM ET/audiobar.txt 生成的 11 列均衡器键位映射
  theme.rs           配色、字体、egui 样式、程序化图标
  widgets.rs         自绘控件：卡片、开关、分段器、滑杆、色块、矢量图标、87 键键盘画布
  platform.rs        Win32：单实例互斥量、深色标题栏/圆角、开机自启
  audio.rs           WASAPI 环回采集、FFT、11 频段、4 种风格渲染、实时帧发送
  pages/             9 个页面（dashboard/lighting/perkey/keymap/macro/music/profiles/settings/about）
  device/
    transport.rs     Win32 HID：SetupAPI 枚举、CreateFileW、HidD_Get/SetFeature、重叠 IO
    protocol.rs      有线 520 字节 Feature Report 协议 + 无线 20 字节 Output Report 协议
    worker.rs        单线程设备工作者：串行化全部读写、热插拔、电池轮询、写后校验
```

设计要点：

- **单一设备所有者**：只有 `f87-device` 线程持有 HID 句柄，UI 通过通道发请求，避免并发与竞态。
- **纯模型 + 边界校验**：`model.rs` 不碰硬件，配置块/色板/按键层写前校验，长度、标记 `5A A5`、取值范围全部检查。
- **读-改-写**：设置页修改去抖/休眠只改目标字节；灯光/逐键先取当前配置块再改，保留其他字段。
- **回读确认**：写入后读取配置块（及按键层/宏），失败时保留旧缓存并可重试。
- **实时帧不落盘**：音乐律动走直连实时帧（有线 `0x08` Feature、无线 `0x88` 分组流），不写板载；停止后键盘自动恢复。
- **安全兜底**：默认层 Fn 槽（LED 59）禁止改派，保证 `Fn+Esc` 复位路径始终可用；本程序不会发送固件复位指令 `0x11`。

## 协议要点

| 连接 | ID | 通道 |
|---|---|---|
| USB 有线 | `258A:010C` | 厂商集合（Usage Page `0xFF00`），Feature Report `0x06`，520 字节 |
| 2.4G 无线 | `3554:FA09` | 厂商集合（`0xFF02`），Output/Input Report `0x13`，20 字节 |

有线 Feature Report 头：`06 op sub 00 chunks index len_lo len_hi`，负载从第 8 字节开始，分块 512 字节；
读操作 `op | 0x80`。主要操作码：`0x82` 身份/型号、`0x84/0x04` 配置、`0x8A/0x0A` 色板、`0x86/0x06` 逐键、
`0x83/0x03` 按键层、`0x85/0x05` 宏、`0x08` 实时帧。

无线帧：`13 cmd sub seq len data[14] checksum`，`checksum = sum(bytes[0..19]) & 0xFF`。
配置 `0x44/0x04`、色板 `0x09`、逐键 `0x02`、保存 `0x0A`、电量 `0x4A`、实时帧 `0x88`。

配置块 128 字节关键偏移：`3` 去抖档位、`9` 逐键标志、`10` 灯效硬件模式、`12` 颜色模式（1 色板 / 3 出厂）、
`18..21` 侧灯、`24` 休眠（30 秒单位）、`56..93` 灯效亮度/速度对、`126..127` 为 `5A A5`。
自定义逐键使用硬件模式 18 + 配置位 9 = 1（OEM 配置里另有模式 21，但 F87 Pro 固件上 21 会熄灭，已按实测资料采用 18）。

按键代码 4 字节：`00 mods k2 k1` 键盘（`mods` 位：Ctrl 1 / Shift 2 / Alt 4 / Win 8，右修饰 16/32/64/128），
`02 00 hi lo` 多媒体，`03 mode count idx` 宏，`07 00 00 id` 系统，`08 f a t` 灯光控制，`0D n 00 00` Fn。
按键层为 128 个 little-endian u32，槽 127 为 `00 00 5A A5`。

宏缓冲 4096 字节：头部 N×`{u16 offset, u16 size}`，每条记录 `u8 名称字节数 + UTF-16LE 名称 + 4 字节事件`；
事件：`[按下标志|类型<<4|延时高 4 位] [延时中 8 位] [延时低 8 位] [码值]`。

## 数据文件

`%LOCALAPPDATA%\F87Studio\`

- `settings.json`：语言、上次页面、音乐律动参数、开机自启。
- `cache.json`：最近一次成功读到的设备状态（配置/色板/逐键/层/宏），无线模式缺块时用它补全。
- `profiles\*.json`：本地配置档案（与 `cache.json` 同格式）。

## 测试

```powershell
cargo test
```

9 个单元测试覆盖：默认配置/色板/按键层校验、动作码往返、宏编解码往返、色板/逐键读写、
配置块字段访问器、有线 Feature Report 头、无线读/保存/电量帧校验和、无线配置分块。

实机验证（Windows 11 + USB 有线）：

- `HidD_GetFeature` 必须在缓冲区首字节填入 Report ID `0x06`，否则返回 `ERROR_INVALID_PARAMETER (87)`；修复后枚举与读取正常。
- 读取：型号/身份 `03 00 00 00 01 0B`，配置块、色板、逐键、4 个按键层、宏缓冲均成功读回。
- 写入：对当前配置块做无改动写入（op `0x04`），回读与原文一致。
- 界面已实际启动并逐页截图检查（见 `docs/screenshots/`）。

实机验证（2.4G 接收器 `3554:FA09`，键盘切到 2.4G 模式并唤醒）：

- 枚举到 `0xFF02` 厂商集合（Input/Output Report 均为 20 字节），界面显示「2.4G 已连接」与电量。
- 读取：配置块 10 个分片（`13 44 0A seq …`）全部收齐并通过校验，当前灯效/亮度等与有线读取一致。
- 写入：对当前配置块做无改动写入（`0x04/0x0A` + `0x0A` 保存）后回读一致。
- 修复要点：接收器在约 4 ms 间隔内连续回送 10 个分片，HID 驱动只在有挂起读取时保留输入报告；原先发送后 `sleep(50ms)` 再读会丢失分片（只能收到 4–5 个）。现改为发送后立即持续读取，并在 700 ms 内未收齐时整帧重发（最多 3 次）。

## 参与贡献

欢迎提交 Issue 和 Pull Request。提交前请运行 `cargo test --release --locked`，并说明测试所使用的连接方式（USB 有线 / 2.4G 无线）、键盘型号与固件版本。涉及硬件写入的改动请附上回读结果；未做实机验证的部分请在 PR 中明确标注。

## 已知限制

- **固件更新、云端配置、账号中心**属于厂商在线服务，本程序只接管本地 HID 配置通道，不包含这些功能。
- **2.4G 下的改键与宏写入**未做硬件验证：OEM 的无线协议文档只覆盖配置、色板、逐键、保存、电量、实时帧，因此无线模式仅允许本地编辑，写入请用 USB 数据线（界面会提示）。
- 箭头上方灯条由键盘固件自行控制（`Fn+Left Shift` 循环），不提供软件设置。
- 本程序不会发送 `0x11` 固件复位；恢复默认通过写入出厂配置/色板/逐键/层/宏实现。
- 键盘处于 2.4G 休眠时不会回复，按任意键唤醒后点「刷新设备」即可读回。
- 关闭窗口即退出，未实现最小化到系统托盘。
- 验证范围：USB 有线与 2.4G 无线均已实机验证（设备枚举、配置块读取、配置块无改动写入后回读一致）；无线模式的色板/逐键/实时帧写入与电量读取除上述验证外，仍建议实际使用中留意。

## 致谢

协议逆向成果来自以下开源项目（本项目只参考其协议结论，代码为独立实现）：

- [marcoslor/Aula-F87-Controller](https://github.com/marcoslor/Aula-F87-Controller) — 2.4G 协议与音频流
- [RadianceADM/aula-f87-control-rs](https://github.com/RadianceADM/aula-f87-control-rs) — F87 Pro 配置块与有线协议核对
- [ErenHarmandal/taktil](https://github.com/ErenHarmandal/taktil) — `CDevG5KB` 按键层与宏编码
- [OpenRGB Sinowealth Controller](https://gitlab.com/CalcProgrammer1/OpenRGB) — 直连实时帧

设备定义与灯效文案依据对 OEM 安装包中 `Dev\kb\F87PRO\KB.ini` 与 `Text\sc\text.xml` 的分析整理。应用图标为本项目自绘的原创资源（`assets/appico.ico`，同样以 MIT 许可发布），不含厂商美术资源。

本项目是非官方社区项目，与 AULA 官方无关。AULA、F87 等名称与商标归其权利人所有。

## 许可

MIT（见 `LICENSE`）。
