<div align="center">
  <img src="../../images/omenspace.png" alt="Logo de OMEN Space" width="110" />

  # OMEN Space

  **Centro de control nativo en Linux para portátiles HP OMEN, Victus y Transcend.**  
  Escrito íntegramente en **Rust** con **GTK4 y Libadwaita** para un rendimiento instantáneo y mínimo consumo.

  <p>
    <a href="https://github.com/omenspace/omen-space/releases/latest">
      <img src="https://img.shields.io/badge/Versi%C3%B3n-v2.9.1-e11d48?style=flat-square" alt="Versión v2.9.1" />
    </a>
    <a href="../../LICENSE">
      <img src="https://img.shields.io/badge/Licencia-GPL--3.0-10b981?style=flat-square" alt="Licencia" />
    </a>
    <img src="https://img.shields.io/badge/Lenguaje-Rust-f97316?style=flat-square" alt="Rust" />
    <img src="https://img.shields.io/badge/Interfaz-GTK4%20%2B%20Libadwaita-3b82f6?style=flat-square" alt="GTK4" />
  </p>

  <p>
    <a href="../../README.md">English</a> · <a href="README.tr.md">Türkçe</a> · <b>Español</b> · <a href="README.zh-CN.md">简体中文</a>
  </p>

  <br />
  <img src="../../images/perf.png" width="92%" alt="OMEN Space — Rendimiento y Barra de Telemetría" />
</div>

---

## Descripción general

**OMEN Space** ofrece control total del hardware en Linux mediante un daemon nativo en Rust (~3 MB) y una interfaz moderna en GTK4 + Libadwaita.

| Módulo | Funciones principales |
| :--- | :--- |
| **Rendimiento y Refrigeración** | Perfiles térmicos `Eco`, `Balanced` y `Performance`; botones compactos **Sistema PM** y **Eco Batería** junto al encabezado de modos de rendimiento (con detección de `TLP`/`auto-cpufreq`), modos de ventilador `Auto`, `Max`, curvas independientes para CPU y GPU con botón rápido **Nuevo preajuste**, delegación al **EC**, limpieza de polvo y barra de telemetría inferior fija sin cajas (`CPU`, `GPU`, `RAM`, `NVMe`, `Batería`). |
| **Monitor del Sistema** | Pestañas segmentadas **Hardware \| Red**, barra resumen con potencia, modos activos y velocidad de **Red**; gráficos en tiempo real de 60 s para CPU y GPU, discos, batería, metadatos de firmware (`OS`, `BIOS`, `EC`, `NVIDIA`) y consola opcional **Network Booster** (`CAKE`, prioridad de juegos, `Dual Force` y límites por aplicación). |
| **Energía y Batería** | Limitador de carga de batería HP WMI `0x2B` / nativo con histéresis (`stop`/`start`, protección apagado `hold` y bypass único al 100 %), límites Intel RAPL `PL1`/`PL2`, `TCC Offset`, undervolt por MSR (`UV_LOCK`), GPU Dynamic Boost y ajustes AMD Ryzen SMU. |
| **Selector de Gráficos (MUX y PRIME)** | Cambio validado por hardware entre **Hybrid (MSHybrid)**, **Discrete (dGPU)**, **Advanced Optimus** e **Integrated**, enrutamiento de pantallas, estado pasivo `D3cold` y copia rápida de **PRIME Offload**. |
| **RGB Studio** | Iluminación RGB de 4 zonas, zona única (Victus), barra de luz frontal, Desktop RGB y teclado por tecla HID (Darfon `0d62:54bf` / `0d62:30bf` y Primax `0xFF13`) con vista previa sincronizada, preajustes por tecla guardados, calibración física y detección automática de distribución (`EN`/`DE`/`TR-Q`/`IT`/`ES`). |
| **Control Rápido (`Shift+F2`, configurable)** | Superposición flotante nativa en Libadwaita con atajos de teclado (`1–3`, `Q/W/E`), soporte de teclas en múltiples dispositivos y telemetría en vivo. |
| **Centro de Ajustes Unificado** | Pestañas **General \| Actualizaciones \| Diagnóstico** con volcado completo para GitHub, comprobación OTA + `fwupd` (LVFS) y perfiles automáticos por aplicación. |
| **Seguridad y Privacidad** | Auditoría de postura de seguridad (Secure Boot, firma MOK, TPM, bloqueo del kernel, mitigaciones de CPU, BIOS/fwupd, LUKS y cortafuegos), autorización Polkit (`everyday`/`sensitive`) con historial de cambios, prueba de 60 s para undervolt, bloqueo de cámara web y micrófono, alertas opcionales de BadUSB / puertos TCP y actualizaciones compiladas desde fuente propiedad de `root`. |

---

## Instalación rápida

```bash
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --stable
```

Para instalar directamente desde la rama `main` (canary):

```bash
curl -sSL https://raw.githubusercontent.com/omenspace/omen-space/main/install.sh | sudo bash -s -- --canary
```

---

## Galería

<p align="center">
  <img src="../../images/monitor.png" width="49%" alt="Monitor del Sistema" />
  <img src="../../images/network.png" width="49%" alt="Red y Booster" />
</p>
<p align="center">
  <img src="../../images/undervolt.png" width="49%" alt="Batería y Límite de Carga" />
  <img src="../../images/mux.png" width="49%" alt="MUX Switch" />
</p>
<p align="center">
  <img src="../../images/keyboard.png" width="49%" alt="RGB Studio" />
  <img src="../../images/macro-keys.png" width="49%" alt="Teclas Macro" />
</p>
<p align="center">
  <img src="../../images/appprofiles.png" width="49%" alt="Gestor de Perfiles" />
  <img src="../../images/security.png" width="49%" alt="Seguridad y Privacidad" />
</p>
<p align="center">
  <img src="../../images/settings.png" width="49%" alt="Ajustes" />
  <img src="../../images/updater.png" width="49%" alt="Ajustes — Actualizaciones" />
</p>

<details>
<summary><b>Más vistas (Diagnóstico, Control Rápido y CLI)</b></summary>
<br />
<p align="center">
  <img src="../../images/diagnostic.png" width="49%" alt="Ajustes — Diagnóstico" />
  <img src="../../images/cli.png" width="49%" alt="CLI interactiva" />
</p>
<p align="center">
  <img src="../../images/overlay.png" width="48%" alt="OMEN Quick Control" />
</p>
</details>

---

## Novedades en v2.9.1

- **Undervolt por BIOS y protección contra fallos (`driver/hp-wmi.c`, `omen-space-daemon`, `omen-gui`):** Soporte WMI BIOS para `8BC2` cuando MSR `0x150` está bloqueado, límite de 50 mV por reinicio y registro persistente de fallos.
- **Curva de ventiladores enlazada y `auto-cpufreq` (`omen-gui`, `omen-space-daemon`, `#544`):** Opción de curva única para CPU/GPU y sincronización de perfiles con `auto-cpufreq` (`--force=performance` / `--force=reset`).
- **Placa `8F1D` y seguridad de informes (`driver/hp-wmi.c`, `omen-space-daemon`, `#578`):** Soporte completo para HyperX OMEN 16-am2xxx (`8F1D`) e informes seguros en `/var/lib/omen-space-daemon/reports`.

Consulta el historial completo en [CHANGELOG.md](../../CHANGELOG.md).

---

## Documentación y Seguridad

- **[Registro de cambios](../../CHANGELOG.md)** · **[Política de seguridad](../../SECURITY.md)** · **[Guía de instalación](../INSTALACION.es.md)**

---

## Créditos y Licencia

### Equipo Principal y Mantenedores

<table>
  <tr>
    <td align="center"><a href="https://github.com/yunusemreyl"><img src="https://github.com/yunusemreyl.png?size=112" width="56" alt="yunusemreyl" /><br /><sub><b>yunusemreyl</b></sub></a><br /><sub>Fundador y Desarrollador Principal</sub></td>
    <td align="center"><a href="https://github.com/EttoreCSenatore"><img src="https://github.com/EttoreCSenatore.png?size=112" width="56" alt="EttoreCSenatore" /><br /><sub><b>EttoreCSenatore</b></sub></a><br /><sub>Mantenedor</sub></td>
    <td align="center"><a href="https://github.com/tuxov"><img src="https://github.com/tuxov.png?size=112" width="56" alt="tuxov" /><br /><sub><b>tuxov</b></sub></a><br /><sub>Líder del Módulo del Kernel</sub></td>
    <td align="center"><a href="https://github.com/ktarxhun"><img src="https://github.com/ktarxhun.png?size=112" width="56" alt="ktarxhun" /><br /><sub><b>ktarxhun</b></sub></a><br /><sub>Equipo Principal</sub></td>
    <td align="center"><a href="https://github.com/Dmitriy-Romanov"><img src="https://github.com/Dmitriy-Romanov.png?size=112" width="56" alt="Dmitriy-Romanov" /><br /><sub><b>Dmitriy-Romanov</b></sub></a><br /><sub>Equipo Principal</sub></td>
    <td align="center"><a href="https://github.com/has2903"><img src="https://github.com/has2903.png?size=112" width="56" alt="has2903" /><br /><sub><b>has2903</b></sub></a><br /><sub>Triaje y Traducción</sub></td>
    <td align="center"><a href="https://github.com/Megh-Rana"><img src="https://github.com/Megh-Rana.png?size=112" width="56" alt="Megh-Rana" /><br /><sub><b>Megh-Rana</b></sub></a><br /><sub>Triaje</sub></td>
  </tr>
</table>

### Colaboradores de la Comunidad

<a href="https://github.com/omenspace/omen-space/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=omenspace/omen-space" alt="Colaboradores de OMEN Space" />
</a>

<details>
<summary><b>Evaluadores, Traductores y Colaboradores de la Comunidad</b></summary>

[@ManOfDiamond](https://github.com/ManOfDiamond), [@WoofahRayetCode](https://github.com/WoofahRayetCode), [@Lusty1455](https://github.com/Lusty1455), [@xcellsior](https://github.com/xcellsior), [@aloshy0](https://github.com/aloshy0), [@henfiber](https://github.com/henfiber), [@adrianatencia](https://github.com/adrianatencia), [@CodesRahul96](https://github.com/CodesRahul96), [@TitoTFP](https://github.com/TitoTFP), [@SafSaf0999](https://github.com/SafSaf0999), [@yijean34-source](https://github.com/yijean34-source), [@ASPRNG-PRGMR](https://github.com/ASPRNG-PRGMR), [@GarsGeekGM](https://github.com/GarsGeekGM), [@ShyVortex](https://github.com/ShyVortex), [@CrosserGamer](https://github.com/CrosserGamer), [@rayyanekaputra](https://github.com/rayyanekaputra), [@darmovys](https://github.com/darmovys), [@elsinoro](https://github.com/elsinoro), [@NotPittan](https://github.com/NotPittan), [@Alvaromarr](https://github.com/Alvaromarr), [@corruptnova](https://github.com/corruptnova), [@bill-finan](https://github.com/bill-finan), [@thatfrozenfrog](https://github.com/thatfrozenfrog) y [@ErenAkbar](https://github.com/ErenAkbar).

</details>

### Licencia

Distribuido bajo la licencia **GPL-3.0-only**. Los iconos integrados **Remix Icon** usan la licencia **Apache-2.0**.  
*OMEN Space es un proyecto independiente de código abierto y no está afiliado ni respaldado por HP Inc.*
