<div align="center">
  <img src="../../images/omenspace.png" alt="OMEN Space Logo" width="110" />

  # OMEN Space

  **专为 HP OMEN、Victus 和 Transcend 笔记本电脑打造的原生 Linux 硬件控制中心。**  
  基于 **Rust** 与 **GTK4 + Libadwaita** 从零构建，带来近乎零开销的响应体验。

  <p>
    <a href="https://github.com/omenspace/omen-space/releases/latest">
      <img src="https://img.shields.io/badge/%E7%89%88%E6%9C%AC-v2.9.1-e11d48?style=flat-square" alt="版本 v2.9.1" />
    </a>
    <a href="../../LICENSE">
      <img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-GPL--3.0-10b981?style=flat-square" alt="许可证" />
    </a>
    <img src="https://img.shields.io/badge/%E8%AF%AD%E8%A8%80-Rust-f97316?style=flat-square" alt="Rust" />
    <img src="https://img.shields.io/badge/%E7%95%8C%E9%9D%A2-GTK4%20%2B%20Libadwaita-3b82f6?style=flat-square" alt="GTK4" />
  </p>

  <p>
    <a href="../../README.md">English</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.es.md">Español</a> · <b>简体中文</b>
  </p>

  <br />
  <img src="../../images/perf.png" width="92%" alt="OMEN Space — 性能模式与固定遥测栏" />
</div>

---

## 概览

**OMEN Space** 使用约 3 MB 的原生 Rust 守护进程与流畅的 GTK4 桌面界面，替代臃肿的后台工具。通过特权 D-Bus 服务直接与 HP WMI/ACPI 接口、嵌入式控制器（EC）寄存器、Intel RAPL / MSR、AMD Ryzen SMU 以及 USB HID 灯效控制器通信。

| 模块 | 核心功能 |
| :--- | :--- |
| **性能与散热** | `Eco`、`Balanced` 与 `Performance` BIOS 温控模式；**性能模式**标题栏内置紧凑的 **系统电源同步** 与 **电池省电** 开关（支持 `TLP`/`auto-cpufreq` 识别），智能 `Auto` 散热、`Max` 全速模式、支持一键保存 **新建预设** 的独立 CPU & GPU 多点自定义风扇曲线、**交由 EC 控制**、风扇除尘模式以及无边框**底部固定遥测栏**（`CPU`、`GPU`、`RAM`、`NVMe`、`电池`）。 |
| **系统监控** | 分段式 **硬件 \| 网络** 标签页、包含实时 **网络** 速率的顶部摘要条；CPU 与 GPU 60 秒 **功耗 / 温度 / 负载** 面积图、分盘符存储与电池健康遥测、固件信息（`OS`、`BIOS`、`EC`、`NVIDIA`）以及可选的 **Network Booster**（`CAKE` 降延迟、游戏优先、`Dual Force` 与按应用限速）。 |
| **功耗与电池** | 支持滞回控制（`stop`/`start` 阈值、关机 `hold` 保护、单次 100% 旁路）的 HP WMI `0x2B` / 原生电池充电限制器、实时 Intel RAPL `PL1`/`PL2` 功耗墙、`TCC Offset`、MSR 降压（含 `UV_LOCK` 检测）、GPU Dynamic Boost（`cTGP`/`PPAB`）与 AMD Ryzen SMU 调校。 |
| **显卡切换（MUX 与 PRIME）** | 基于 BIOS `/sys/devices/platform/hp-wmi/gpu_mux_supported_modes` 的硬件级 **混合（Hybrid）**、**独显直连（Discrete）**、**Advanced Optimus** 与 **纯核显（Integrated）** 切换、实时显示输出路由、被动 `D3cold` 状态检测以及一键复制 Steam/应用 **PRIME Offload** 启动命令。 |
| **RGB 灯效工作室** | 支持 OMEN 4 分区、Victus 单区、机身灯条（Lightbar）、桌面 RGB 与 HID 单键 RGB（Darfon `0d62:54bf` / `0d62:30bf` + Primax `0xFF13` McuSDK2），具备守护进程同步预览、命名单键预设、物理灯位校准、系统键盘布局自动识别（`EN`/`DE`/`TR-Q`/`IT`/`ES`）与低延迟灯效动画。 |
| **快捷控制浮窗（默认 `Shift+F2`，可自定义）** | 原生 Libadwaita 悬浮面板，支持快捷键操作（`1–3`、`Q/W/E`）、多设备 evdev 热键监听，并与系统托盘及主界面实时同步遥测条。 |
| **统一设置中心** | 简洁的 **常规 \| 更新 \| 诊断** 分栏，提供一键生成 GitHub **完整系统信息导出**、OTA + `fwupd`（LVFS）更新检查、冲突服务检测、Feral GameMode 自动联动、单文件设置备份/恢复以及按应用自动切换配置。 |
| **安全与隐私** | 只读系统安全态势检查（Secure Boot、MOK 驱动签名、TPM、内核锁定、CPU 漏洞缓解、BIOS/fwupd、LUKS 与防火墙）、Polkit 分级授权（`everyday`/`sensitive`）及可检索变更历史、降压 60 秒试用保护、USB 摄像头与麦克风隐私锁定、可选 BadUSB / TCP 监听告警，以及仅使用 root 所属缓存源构建的应用内更新。 |

---

## 安装

运行一键安装脚本即可自动检测发行版、安装构建依赖、编译工作区并注册 DKMS 内核驱动（`hp-wmi` 与 `hp-omen-extra`）：

```bash
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --stable
```

如需直接跟踪 `main` 分支的最新提交（canary）：

```bash
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --canary
```

<details>
<summary><b>手动构建、Arch Linux（PKGBUILD）、NixOS 与卸载</b></summary>

#### 手动安装（Ubuntu/Debian、Fedora、Arch、openSUSE）
```bash
git clone https://github.com/omenspace/omen-space.git
cd omen-space
sudo ./setup.sh install
```

#### Arch Linux (`makepkg`)
```bash
git clone https://github.com/omenspace/omen-space.git
cd omen-space
makepkg -si
```

#### NixOS (Flakes)
```bash
nix profile install github:omenspace/omen-space
```

#### 更新或卸载
```bash
sudo ./setup.sh update      # 拉取最新更改、重新编译并安装
sudo ./setup.sh uninstall   # 干净移除守护进程、界面与 DKMS 模块
```
</details>

---

## 界面预览

<p align="center">
  <img src="../../images/monitor.png" width="49%" alt="系统监控" />
  <img src="../../images/network.png" width="49%" alt="网络与加速" />
</p>
<p align="center">
  <img src="../../images/undervolt.png" width="49%" alt="电池与充电限制" />
  <img src="../../images/mux.png" width="49%" alt="MUX Switch" />
</p>
<p align="center">
  <img src="../../images/keyboard.png" width="49%" alt="RGB 灯效工作室" />
  <img src="../../images/macro-keys.png" width="49%" alt="宏按键" />
</p>
<p align="center">
  <img src="../../images/appprofiles.png" width="49%" alt="应用配置管理器" />
  <img src="../../images/security.png" width="49%" alt="安全与隐私" />
</p>
<p align="center">
  <img src="../../images/settings.png" width="49%" alt="设置中心" />
  <img src="../../images/updater.png" width="49%" alt="设置 — 更新" />
</p>

<details>
<summary><b>更多视图（诊断、快捷控制浮窗与交互式 CLI）</b></summary>
<br />
<p align="center">
  <img src="../../images/diagnostic.png" width="49%" alt="设置 — 诊断" />
  <img src="../../images/cli.png" width="49%" alt="交互式 CLI" />
</p>
<p align="center">
  <img src="../../images/overlay.png" width="48%" alt="OMEN 快捷控制浮窗" />
</p>
</details>

---

## 架构

| 组件 | 职责 |
| :--- | :--- |
| **`omen-space-daemon`** | Root 系统服务（支持 `systemd` 与原生 `OpenRC`），通过 D-Bus（`org.hp.omen.*`）管理 WMI、ACPI、sysfs、EC、MSR/RAPL 与 HID 设备。 |
| **`omen-gui`** | 原生 GTK4 + Libadwaita 桌面应用，支持延迟页面初始化、界面缩放（`Ctrl+Shift++` / `-`）与即时多语言切换（**English**、**Türkçe**、**Español**、**简体中文**、**Italiano**）。 |
| **`omen-overlay`** | 轻量级快捷控制浮窗（默认 `Shift+F2`，可在设置中修改），与守护进程和主界面实时同步。 |
| **`omen-tray`** | StatusNotifierItem 系统托盘程序，用于快速切换性能模式及后台热键响应。 |
| **`omen-cli`** | 可脚本化的命令行工具与交互式 TUI（`omen-cli system info`、`omen-cli overlay toggle`、`omen-cli system check-update`）。 |
| **`hp-omen-extra`** | 自定义 DKMS 内核驱动包（`hp-wmi` + `hp-omen-extra`），支持 Secure Boot MOK 自动签名（`.ko.xz`/`.ko.zst`），提供风扇 PWM、温控模式、GPU TGP/PPAB 与 RGB 分区控制。 |

---

## v2.9.1 更新亮点

- **BIOS 降压与崩溃保护加固（`driver/hp-wmi.c`、`omen-space-daemon`、`omen-gui`）：** 当 MSR `0x150` 被锁定时为 `8BC2`（Victus 16-r0xxx）提供 WMI BIOS 降压支持，每次重启步进上限 50 mV，并持久化崩溃保护状态。
- **风扇单曲线联动与 `auto-cpufreq` 协同（`omen-gui`、`omen-space-daemon`、`#544`）：** 自定义风扇曲线与预设编辑器新增联动单曲线选项，并在启用 `auto-cpufreq` 时按性能/平衡/节能模式自动切换 `--force=performance` 与 `--force=reset`。
- **`8F1D` 机型支持与诊断报告安全加固（`driver/hp-wmi.c`、`omen-space-daemon`、`#578`）：** 新增 HyperX OMEN 16-am2xxx（`8F1D`）热配置与 GPU cTGP/PPAB 支持，并将 root 诊断报告移至 `/var/lib/omen-space-daemon/reports`。

完整历史变更请参阅 [CHANGELOG.md](../../CHANGELOG.md)。

---

## 文档与安全

- **[更新日志（Changelog）](../../CHANGELOG.md)** · **[安全政策](../../SECURITY.md)**
- **[架构图](../architecture.md)** · **[后端守护进程](../backend.md)** · **[内核驱动](../driver.md)** · **[图形界面](../gui.md)** · **[命令行工具](../cli.md)** · **[贡献指南](../CONTRIBUTING.md)**

---

## 致谢与许可证

### 核心团队与维护者

<table>
  <tr>
    <td align="center"><a href="https://github.com/yunusemreyl"><img src="https://github.com/yunusemreyl.png?size=112" width="56" alt="yunusemreyl" /><br /><sub><b>yunusemreyl</b></sub></a><br /><sub>创始人兼首席开发者</sub></td>
    <td align="center"><a href="https://github.com/EttoreCSenatore"><img src="https://github.com/EttoreCSenatore.png?size=112" width="56" alt="EttoreCSenatore" /><br /><sub><b>EttoreCSenatore</b></sub></a><br /><sub>项目维护者 (Maintainer)</sub></td>
    <td align="center"><a href="https://github.com/tuxov"><img src="https://github.com/tuxov.png?size=112" width="56" alt="tuxov" /><br /><sub><b>tuxov</b></sub></a><br /><sub>内核模块负责人</sub></td>
    <td align="center"><a href="https://github.com/ktarxhun"><img src="https://github.com/ktarxhun.png?size=112" width="56" alt="ktarxhun" /><br /><sub><b>ktarxhun</b></sub></a><br /><sub>核心成员</sub></td>
    <td align="center"><a href="https://github.com/Dmitriy-Romanov"><img src="https://github.com/Dmitriy-Romanov.png?size=112" width="56" alt="Dmitriy-Romanov" /><br /><sub><b>Dmitriy-Romanov</b></sub></a><br /><sub>核心成员</sub></td>
    <td align="center"><a href="https://github.com/has2903"><img src="https://github.com/has2903.png?size=112" width="56" alt="has2903" /><br /><sub><b>has2903</b></sub></a><br /><sub>问题分诊与本地化</sub></td>
    <td align="center"><a href="https://github.com/Megh-Rana"><img src="https://github.com/Megh-Rana.png?size=112" width="56" alt="Megh-Rana" /><br /><sub><b>Megh-Rana</b></sub></a><br /><sub>问题分诊</sub></td>
  </tr>
</table>

### 社区贡献者

<a href="https://github.com/omenspace/omen-space/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=omenspace/omen-space" alt="OMEN Space 贡献者墙" />
</a>

<details>
<summary><b>社区测试人员、译者与贡献者</b></summary>

[@ManOfDiamond](https://github.com/ManOfDiamond)、[@WoofahRayetCode](https://github.com/WoofahRayetCode)、[@Lusty1455](https://github.com/Lusty1455)、[@xcellsior](https://github.com/xcellsior)、[@aloshy0](https://github.com/aloshy0)、[@henfiber](https://github.com/henfiber)、[@adrianatencia](https://github.com/adrianatencia)、[@CodesRahul96](https://github.com/CodesRahul96)、[@TitoTFP](https://github.com/TitoTFP)、[@SafSaf0999](https://github.com/SafSaf0999)、[@yijean34-source](https://github.com/yijean34-source)、[@ASPRNG-PRGMR](https://github.com/ASPRNG-PRGMR)、[@GarsGeekGM](https://github.com/GarsGeekGM)、[@ShyVortex](https://github.com/ShyVortex)、[@CrosserGamer](https://github.com/CrosserGamer)、[@rayyanekaputra](https://github.com/rayyanekaputra)、[@darmovys](https://github.com/darmovys)、[@elsinoro](https://github.com/elsinoro)、[@NotPittan](https://github.com/NotPittan)、[@Alvaromarr](https://github.com/Alvaromarr)、[@corruptnova](https://github.com/corruptnova)、[@bill-finan](https://github.com/bill-finan)、[@thatfrozenfrog](https://github.com/thatfrozenfrog) 与 [@ErenAkbar](https://github.com/ErenAkbar)。

</details>

### 许可证

基于 **GPL-3.0-only 许可证** 开源发布。内嵌的 **Remix Icon** 图标基于 **Apache-2.0** 协议授权。  
*免责声明：OMEN Space 是一个独立的开源项目，与 HP Inc. 无任何关联，亦未获得 HP Inc. 的认可。*
