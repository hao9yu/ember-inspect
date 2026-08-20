# Ember Inspect

Ember Inspect 是一个在 Windows 本机运行的硬件查看器。它读取当前电脑已经能拿到的 CPU、GPU、内存、存储、主板和系统信息，并在桌面窗口里展示。

它不是硬件监控套件，也不是评测工具。看不到的信息会标成「不可用」，推导出的信息会标成「推导」。

当前版本：`1.0.0-rc.1`（发布候选）。

## 当前功能

- 概览：本机 CPU / GPU / 内存 / 存储摘要
- 处理器、显卡、内存、存储、温度、主板、系统详情
- 多 GPU 适配器、多内存模块、多物理磁盘与卷
- Obsidian / Polar / Spectrum 三套主题（深色、浅色、四色散彩）
- 重新扫描（再次读取本机快照）
- 以标准用户运行，不要求管理员权限

## 截图

仓库目前没有附带截图。如需补充，建议放到 `docs/screenshots/`，例如：

- `overview-obsidian.png`
- `overview-polar.png`
- `storage.png`

## 技术栈

- Rust（`ember-model` / `ember-collect` / `ember-normalize`）
- Tauri 2 桌面壳
- 原生 HTML / CSS / JavaScript，无 React / Vue / npm UI 库

唯一前端调用的 Tauri command 是 `get_snapshot`。

## Windows 支持范围

- 目标平台：Windows 10 / 11，64 位（x64）
- 运行时依赖：已安装的 [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) 运行时
- 当前以实际测试为准。本仓库开发机为 Windows 10/11 系 x64 环境，不保证所有 OEM 定制系统或精简系统可用
- 目前不提供 Linux、macOS 或 ARM64 构建

## 从源码运行

需要：

- Windows x64
- [Rust](https://rustup.rs/)（本仓库 `rust-toolchain.toml` 指定 `stable-x86_64-pc-windows-msvc`）
- Visual Studio Build Tools / MSVC

开发运行：

```bat
cargo run -p ember-inspect
```

## 构建 Release

```bat
cargo build -p ember-inspect --release
```

可执行文件：

```text
target\release\ember-inspect.exe
```

可直接双击运行，不需要安装。

本环境未生成 NSIS/MSI 安装包（未安装 `cargo-tauri` 与 NSIS）。安装包不是运行所必需的。若以后需要安装包，可在安装 Tauri CLI 后使用 `cargo tauri build`，并保持 `bundle.active` 仅在需要打包时打开。

## 隐私说明

与当前代码一致的行为：

- 在本机运行，硬件信息只用于窗口内展示
- 不上传硬件信息
- 不连接云端服务
- 不调用 AI API
- 不要求用户账号
- 不要求管理员权限
- 没有自动更新，没有联网检查

主题选择保存在本机 `localStorage`。关闭窗口后不会在后台继续采集。

## 当前限制

- 许多深层硬件信息当前无法读取，会显示「不可用」，而不是猜测
- CPU 当前频率 / 最大频率在不少机器上不可用
- 未实现风扇、功耗、SMART、NAND、Benchmark 或性能评分
- 温度来自本次扫描快照，不是实时监控。本机只显示系统和驱动已经暴露的读数：NVIDIA GPU 走 NVML，磁盘走 Windows 存储温度接口，ACPI 热区若存在会列出。处理器封装温度在很多台式机上系统并不提供，会标成「不可用」
- 软件渲染器（例如 Microsoft Basic Render Driver）会列出来，因为它是真实存在的系统适配器；它不算硬件 GPU
- 不同主板、笔记本和驱动暴露的字段完整度不同
- Windows 版本显示可能同时包含产品名称（例如 Windows 10 Pro）和推导出的家族（例如 Windows 11）；家族项会标明「推导」
- 兼容范围以实际测试为准，不宣传「支持所有硬件的所有信息」

## 开源许可证

本项目使用 MIT License，见仓库根目录 `LICENSE`。该选择与 `Cargo.toml` 中已声明的 `license = "MIT"` 一致。
