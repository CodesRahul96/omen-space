<div align="center">
  <img src="images/omenspace.png" alt="OMEN Space Logo" width="108" />

  # OMEN Space

  **Native Linux hardware control center for HP OMEN, Victus & Transcend laptops.**  
  Written in **Rust** with **GTK4 & Libadwaita**, OS-native window decorations, and bundled **Remix Icons** for identical rendering on every distribution.

  <p>
    <a href="https://github.com/omenspace/omen-space/releases/latest">
      <img src="https://img.shields.io/badge/Release-v2.9.1-e11d48?style=flat-square" alt="Release v2.9.1" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-GPL--3.0-10b981?style=flat-square" alt="License GPL-3.0" />
    </a>
    <img src="https://img.shields.io/badge/Written%20in-Rust-f97316?style=flat-square" alt="Rust" />
    <img src="https://img.shields.io/badge/UI-GTK4%20%2B%20Libadwaita-3b82f6?style=flat-square" alt="GTK4 + Libadwaita" />
  </p>

  <p>
    <b>English</b> · <a href="docs/readme/README.tr.md">Türkçe</a> · <a href="docs/readme/README.es.md">Español</a> · <a href="docs/readme/README.zh-CN.md">简体中文</a>
  </p>

  <br />
  <img src="images/perf.png" width="94%" alt="OMEN Space v2.9.1 — Performance & Equal-Width Telemetry Dock" />
</div>

---

## Features at a Glance

The sidebar is grouped into three collapsible sections (**CONTROL**, **MONITORING**, **SYSTEM**) with a compact **56 px icon-rail** mode and a pinned **Settings** hub.

| Page | Capabilities |
| :--- | :--- |
| **Performance & Undervolt** | Segmented **General \| Undervolt & Power** tabs. Centered animated mode cards (`Eco`, `Balanced`, `Performance`) with hover descriptions, compact Fan Control (`Auto`, `Max`, `Custom`, presets, **Delegate to EC**), CPU/GPU curve editor, equal-width bottom telemetry dock (`CPU` / `GPU` / `RAM` / `NVMe` / `Battery`), plus CPU voltage offsets (60 s trial safety rails), RAPL `PL1`/`PL2`, and `TCC Offset`. |
| **Battery** | Dedicated live battery card with charge/power/cycle/time metrics, 30-day health history graph, and HP WMI `0x2B` / native **Battery Charge Limiter** (`stop`/`start` thresholds, shutdown hold, one-shot 100% bypass). |
| **RGB Studio** | Theme-aware (light/dark) interactive keyboard canvas with automatic OS layout detection (`EN` / `DE` / `TR-Q` / `IT` / `ES`), 4-Zone OMEN, Single-Zone Victus, chassis Lightbar, Desktop RGB, HID Per-Key RGB presets, lamp calibration, and animations. |
| **Macro Keys** *(Experimental)* | P1–P6 layer editor with `curve-pill` layer tabs, active keycap badges, live shortcut/sequence recorder, and a streamlined hardware detection & report panel. |
| **MUX Switch** | Hardware-gated **Hybrid**, **Discrete (dGPU)**, **Advanced Optimus**, and **Integrated** mode cards, connected display routing, passive `D3cold` power state, and one-click **PRIME Offload** launch copy. |
| **System Monitor** | Live summary strip (`System Power`, `Power Profile`, `Fan Mode`, `Network`) with unified CPU & GPU panels, switchable 60-second **Power / Temp / Load** charts, Memory & Storage, Battery summary, and firmware metadata. |
| **Network** | Dedicated single-scroll page with 3-minute throughput & latency telemetry (`WatchNetwork` active while visible), **Network Booster** (`CAKE` lag reduction, game prioritization, `Dual Force`), and per-app usage & bandwidth limits. |
| **Profile Manager** | Single-scroll per-app automation with global enable switch, Feral **GameMode** trigger, custom Wayland/X11 focus rules (header **Add Profile** action), and window detection backend selector. |
| **Security & Privacy** | Segmented **Protection \| Security status \| Change history** hub: camera USB de-authorization & microphone mute, opt-in BadUSB / TCP listener alerts, read-only posture checks (Secure Boot, MOK signing, TPM, lockdown, CPU mitigations, BIOS/fwupd, LUKS, firewall, Polkit, update source), and clearable history (`Security.ClearHistory`). |
| **Settings Hub** | Segmented **General \| Updates \| Diagnostics** hub: inline theme pill (`Auto` / `Light` / `Dark`), interface scaling (`Ctrl+Shift+±` / `0`), runtime language switching (EN/TR/ES/ZH/IT), **System PM** / **Battery Eco** / **Autostart** controls, overlay hotkey keycap recorder, OTA + `fwupd` updates, and one-click GitHub diagnostic dumps. |
| **Quick Control HUD** | Native floating overlay (`Shift+F2`, configurable) with keyboard shortcuts (`1–3`, `Q/W/E`), cross-device evdev hotkey capture, and live telemetry synced with the tray and main window. |

---

## Installation

### One-Line Installer (Recommended)
Automatically detects your distribution (`apt`, `dnf`, `pacman`, `zypper`), installs all build dependencies (including `libudev-dev` and `glib-compile-resources`), compiles the workspace, and sets up the DKMS kernel driver (`hp-wmi` & `hp-omen-extra`):

```bash
# Stable release
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --stable

# Canary (latest commits on main)
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --canary
```

<details>
<summary><b>AUR (Arch Linux), NixOS (Flakes), Manual Build, Update &amp; Uninstall</b></summary>

#### Arch Linux (AUR / `makepkg`)
```bash
yay -S omen-space-git
# or from source:
git clone https://github.com/omenspace/omen-space.git && cd omen-space && makepkg -si
```

#### NixOS (Flakes)
```bash
nix profile install github:omenspace/omen-space
```

#### Manual Build (Ubuntu/Debian, Fedora, Arch, openSUSE)
```bash
git clone https://github.com/omenspace/omen-space.git
cd omen-space
sudo ./setup.sh install
```

#### Update or Uninstall
```bash
sudo ./setup.sh update      # Pull latest changes, rebuild, reinstall & restart daemon
sudo ./setup.sh uninstall   # Remove daemon, UI, and DKMS modules cleanly
```
</details>

---

## Interface Gallery

<p align="center">
  <img src="images/monitor.png" width="49%" alt="System Monitor" />
  <img src="images/network.png" width="49%" alt="Network & Booster" />
</p>
<p align="center">
  <img src="images/undervolt.png" width="49%" alt="Battery & Charge Limiter" />
  <img src="images/mux.png" width="49%" alt="MUX Switch" />
</p>
<p align="center">
  <img src="images/keyboard.png" width="49%" alt="RGB Studio" />
  <img src="images/macro-keys.png" width="49%" alt="Macro Keys" />
</p>
<p align="center">
  <img src="images/appprofiles.png" width="49%" alt="Profile Manager" />
  <img src="images/security.png" width="49%" alt="Security & Privacy" />
</p>
<p align="center">
  <img src="images/settings.png" width="49%" alt="Settings — General" />
  <img src="images/updater.png" width="49%" alt="Settings — Updates" />
</p>

<details>
<summary><b>More Views (Diagnostics, Quick Control HUD &amp; Interactive CLI)</b></summary>
<br />
<p align="center">
  <img src="images/diagnostic.png" width="49%" alt="Settings — Diagnostics" />
  <img src="images/cli.png" width="49%" alt="Interactive CLI" />
</p>
<p align="center">
  <img src="images/overlay.png" width="48%" alt="OMEN Quick Control HUD" />
</p>
</details>

---

## Architecture

| Component | Role |
| :--- | :--- |
| **`omen-space-daemon`** | Root service (`systemd` & `OpenRC`) managing WMI, ACPI, sysfs, EC, MSR/RAPL, and HID devices over D-Bus (`org.hp.omen.*`). |
| **`omen-gui`** | Native GTK4 + Libadwaita desktop app using OS-native window decorations, lazy page init, GResource-bundled Remix Icons, UI scaling (`80–200%`), and instant 5-language switching. |
| **`omen-overlay`** | Lightweight Quick Control HUD (default `Shift+F2`) synchronized in real time with the daemon and main GUI. |
| **`omen-tray`** | StatusNotifierItem tray applet for quick profile switching and global hotkey listening. |
| **`omen-cli`** | Scriptable CLI and interactive TUI (`omen-cli system info`, `omen-cli security status`, `omen-cli overlay toggle`, `omen-cli game-run`). |
| **`hp-omen-extra`** | Custom DKMS kernel drivers (`hp-wmi` + `hp-omen-extra`) with Secure Boot MOK auto-signing exposing fan PWM, thermal profiles, dual-channel `pwm2`, GPU TGP/PPAB, and RGB zones. |

---

## What's New in v2.9.1

- **BIOS Undervolt & Crash Guard Safety (`driver/hp-wmi.c`, `omen-space-daemon`, `omen-gui`):** Added WMI BIOS undervolt storage for `8BC2` (Victus 16-r0xxx) when MSR `0x150` is locked by Secure Boot/BIOS, with 50 mV per-reboot stepping, persistent crash-guard tracking, `setup.sh uninstall` cleanup, and hardened readback/backup handling.
- **Fan Curve & `auto-cpufreq` Coordination (`omen-gui`, `omen-space-daemon`, `#544`):** Added a **Link fans (single curve)** checkbox to the custom fan curve & preset editors, and coordinated OMEN power profiles with `auto-cpufreq` (`--force=performance` in Performance, `--force=reset` in Balanced/Eco) with `-/opt/auto-cpufreq` sandbox write access.
- **Board `8F1D` Support & Daemon Report Security (`driver/hp-wmi.c`, `omen-space-daemon`, `#578`):** Added thermal profile and GPU cTGP/PPAB support for HyperX OMEN 16-am2xxx (`8F1D`), and moved root-written triage/keymap/diagnostic reports out of `/tmp` into bounded `/var/lib/omen-space-daemon/reports` (`O_NOFOLLOW`, polkit `Everyday` checks).

For the full history, see [CHANGELOG.md](CHANGELOG.md).

---

## Documentation & Security

- **[Changelog](CHANGELOG.md)** · **[Security Policy](SECURITY.md)**
- **[Architecture Map](docs/architecture.md)** · **[Backend Daemon](docs/backend.md)** · **[Kernel Driver](docs/driver.md)** · **[GUI](docs/gui.md)** · **[Macro Keys](docs/macro-keys.md)** · **[CLI](docs/cli.md)** · **[Contributing](docs/CONTRIBUTING.md)**

---

## Credits & License

### Core Team & Maintainers

<table>
  <tr>
    <td align="center"><a href="https://github.com/yunusemreyl"><img src="https://github.com/yunusemreyl.png?size=112" width="56" alt="yunusemreyl" /><br /><sub><b>yunusemreyl</b></sub></a><br /><sub>Founder &amp; Lead Developer</sub></td>
    <td align="center"><a href="https://github.com/EttoreCSenatore"><img src="https://github.com/EttoreCSenatore.png?size=112" width="56" alt="EttoreCSenatore" /><br /><sub><b>EttoreCSenatore</b></sub></a><br /><sub>Maintainer</sub></td>
    <td align="center"><a href="https://github.com/ktarxhun"><img src="https://github.com/ktarxhun.png?size=112" width="56" alt="ktarxhun" /><br /><sub><b>ktarxhun</b></sub></a><br /><sub>Core Team</sub></td>
    <td align="center"><a href="https://github.com/Dmitriy-Romanov"><img src="https://github.com/Dmitriy-Romanov.png?size=112" width="56" alt="Dmitriy-Romanov" /><br /><sub><b>Dmitriy-Romanov</b></sub></a><br /><sub>Core Team</sub></td>
    <td align="center"><a href="https://github.com/has2903"><img src="https://github.com/has2903.png?size=112" width="56" alt="has2903" /><br /><sub><b>has2903</b></sub></a><br /><sub>Triage &amp; Localization</sub></td>
    <td align="center"><a href="https://github.com/Megh-Rana"><img src="https://github.com/Megh-Rana.png?size=112" width="56" alt="Megh-Rana" /><br /><sub><b>Megh-Rana</b></sub></a><br /><sub>Triage</sub></td>
  </tr>
</table>

### Community Contributors

<a href="https://github.com/omenspace/omen-space/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=omenspace/omen-space" alt="OMEN Space Contributors" />
</a>

<details>
<summary><b>Community Testers, Translators &amp; Contributors</b></summary>

[@ManOfDiamond](https://github.com/ManOfDiamond), [@WoofahRayetCode](https://github.com/WoofahRayetCode), [@Lusty1455](https://github.com/Lusty1455), [@xcellsior](https://github.com/xcellsior), [@aloshy0](https://github.com/aloshy0), [@henfiber](https://github.com/henfiber), [@adrianatencia](https://github.com/adrianatencia), [@CodesRahul96](https://github.com/CodesRahul96), [@TitoTFP](https://github.com/TitoTFP), [@SafSaf0999](https://github.com/SafSaf0999), [@yijean34-source](https://github.com/yijean34-source), [@ASPRNG-PRGMR](https://github.com/ASPRNG-PRGMR), [@GarsGeekGM](https://github.com/GarsGeekGM), [@ShyVortex](https://github.com/ShyVortex), [@CrosserGamer](https://github.com/CrosserGamer), [@rayyanekaputra](https://github.com/rayyanekaputra), [@darmovys](https://github.com/darmovys), [@elsinoro](https://github.com/elsinoro), [@NotPittan](https://github.com/NotPittan), [@Alvaromarr](https://github.com/Alvaromarr), [@corruptnova](https://github.com/corruptnova), [@bill-finan](https://github.com/bill-finan), [@thatfrozenfrog](https://github.com/thatfrozenfrog), and [@ErenAkbar](https://github.com/ErenAkbar).

</details>

### License

Licensed under the **GPL-3.0-only License**. Bundled UI icons from **Remix Icon** are licensed under **Apache-2.0**.  
*Disclaimer: OMEN Space is an independent open-source project and is not affiliated with or endorsed by HP Inc.*
