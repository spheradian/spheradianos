# Cross-Repository Contracts (`spheradian` <-> `spheradianos`)

Authoritative integration surface connecting **SpheradianOS** (`spheradian/spheradianos`) and the **Spheradian Desktop / Compositor** (`spheradian/spheradian`). See the full UI/UX & Compositor specifications in the [Spheradian Design Wiki](https://github.com/spheradian/spheradian/wiki).

---

## 1. Confirmed Platform Decisions (`R-1` to `R-4`)

| Decision | Summary | Impact on SpheradianOS |
|---|---|---|
| **R-1** | **Isolated Per-Domain XWayland** | Legacy X11 compatibility via rootless per-domain XWayland instances (`xwayland` package permitted in `audit_packages.py`; strictly prohibited in `CoreVault`). |
| **R-2** | **Out-of-Process IPC Extensions** | Zero third-party code in compositor PID; external widgets and `spheradian-shell` (`brush`, ADR-017) communicate via `spheradian-ipc`. |
| **R-3** | **Debian `sid` Base** | Rolling Debian `sid` base with `trixie` Plymouth APT pin (`#45`) and digest-pinned container builds (`scripts/build-spheradian.sh`). |
| **R-4** | **Linux First (BSD Deferred)** | Concentrates engineering on Linux DRM/KMS, Smithay, `seatd`, PipeWire, and M5 kernel isolation. |

---

## 2. Kernel Command-Line & Session CLI Contract (`v1`)

| Flag / Cmdline Parameter | Purpose | Target Presentation |
|---|---|---|
| `spheradian.presentation=sphere\|planisphere\|auto` | Override spatial presentation (`--mode=`) | `Sphere3D` or `Planisphere2D` (`ADR-015`) |
| `spheradian.render=low\|medium\|high\|off` | Clamp or bypass GPU render level (`--render-level=`) | `L0..L3` (`ADR-009`) |
| `spheradian.motion=reduced` | Enforce vestibular-safe zero-flight transitions (`--reduced-motion`) | `Planisphere2D` / instant snap |
| `spheradian.fallback=1` / `spheradian.session=console` | Force recovery console / fallback session | `cage -- foot` / TTY |

---

## 3. Persisted State & Warm-Up Interface (`ADR-009`)

- **Render-Node Warm-Up:** `spheradian` opens `/dev/dri/renderD*` behind Plymouth during `Gather`/`Wake` without stealing DRM master.
- **State File:** `/var/lib/spheradian/render-state` (mode `0600`, `<= 64 KiB`, schema-validated JSON) tracks `(gpu_tuple, settled_level, crash_cap, attempt_unsettled)`. Corrupt or mismatched files are discarded cleanly (`fail-safe`).
- **QoS Slice:** `spheradian-session.service` runs inside `spheradian-session.slice` (`CPUWeight=500`, `IOWeight=500`, `MemoryLow=256M`, `zram` swap).
