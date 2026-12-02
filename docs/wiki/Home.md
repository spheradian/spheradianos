# SpheradianOS System & Architecture Wiki

> **SpheradianOS** — Hardened, minimal Debian-based OS platform powering the **Spheradian** spatial shell and Wayland compositor.

- **Desktop & Compositor Design Wiki:** [`spheradian/spheradian` Wiki](https://github.com/spheradian/spheradian/wiki) *(UI/UX, 20 Design Docs, Spatial Math, Component Library, Accessibility)*
- **Repository Root:** [`spheradian/spheradianos`](https://github.com/spheradian/spheradianos/blob/main/README.md)
- **Security Policy:** See [`SECURITY.md`](https://github.com/spheradian/spheradianos/blob/main/SECURITY.md) *(Vulnerability reporting & private security boundaries)*

---

## Boot & Session Flow Overview

```mermaid
flowchart LR
    BL["GRUB-EFI / ISOLINUX (0s zero-prompt)"] --> KRN["Linux Kernel (simpledrm / KMS)"]
    KRN --> PLY["Plymouth spheradian + boot-watch + audio-synth"]
    PLY --> SESS["spheradian-session.service (spheradian-session.slice)"]
    SESS -->|"M1: cage / M2+: Direct DRM/KMS"| DE["spheradian (Sphere3D / Planisphere2D)"]
    SESS -->|"Double fault or fallback=1"| REC["Emergency Recovery Console (foot + brush)"]
```

---

## Wiki Map

| Page | Description |
|---|---|
| [[Product-Vision]] | Core product direction, modest hardware focus, and OS goals |
| [[Architecture]] | System layers, init/Plymouth/session runtime, and service boundaries |
| [[Distro-Design]] | Debian base (`sid` per R-3), package auditing rules, and image budgets |
| [[Boot-Experience]] | Zero-prompt bootloader, Plymouth timeline (`Ignite -> Gather -> Wake`), fault testing |
| [[Engineering-Plan]] | Milestone plan (`M0..M6`), TDD requirements, and quality gates |
| [[Organization]] | Repo structure, governance, and Fabrintek/Spheradian relationship (`ADR-011`) |
| [[ADR-Index]] | Full table of Architecture Decision Records (`ADR-001`..`ADR-017`) |
| [[Cross-Repo-Contracts]] | CLI flags, kernel cmdline switches, `render-state` (`ADR-009`), `R-1..R-4` |
| [[References]] | External architectural references (Qubes, secureblue, Smithay, brush, etc.) |
