# ADR-018: Debian `sid` Rolling Base with Temporary `trixie` Plymouth Pin

**Date:** 2026-11-29  
**Status:** Accepted  
**Author:** SpheradianOS Team  
**Approver:** Fábio Mendes (`mendsec`)  
**Confidence:** High  
**Impact:** High  
**Reversibility:** Medium

## 1. Context and Problem

SpheradianOS targets modern Wayland/Vulkan graphics (`wgpu` / Mesa / Lavapipe), PipeWire low-latency audio, and current Linux kernel hardware enablement across both modern and older x86_64 devices. Building early milestones on Debian `trixie` froze kernel, Mesa, and PipeWire stacks behind upstream graphics and Wayland compositor fixes required by `spheradian` and our M1/B5 milestones.

At the same time, Debian `sid` snapshot `plymouth` `26.134.222-1` introduced an `initramfs` boot crash tracked in Issue #45.

## 2. Decision

1. **Switch `auto/config` to `--distribution sid`** with `--updates false --security false --backports false` (Debian `sid` carries updates and security fixes directly in the rolling `main` suite rather than separate `-updates`/`-security` pockets).
2. **Preserve all minimal-image and security invariants:**
   - `--variant=minbase`, `--apt-recommends false`, `--apt-indices false`, `--debian-installer none`, `--chroot-squashfs-compression-type zstd`, `--firmware-binary false`, `--firmware-chroot false`.
   - Zero forbidden packages enforced by `scripts/audit_packages.py` (including `xwayland`, `xorg`, `xserver-xorg`, heavyweight DEs, display managers, and telemetry/cleartext daemons).
3. **Security update story:**
   - During M1–M3 live-ISO development, rebuilt images pull current signed Debian `sid` security fixes directly from `deb.debian.org` on every scheduled/PR image build.
   - Starting at M4 (atomic system layer, ADR-011 / ADR-013), installed systems receive signed, tested immutable OS snapshots rather than unvalidated in-place `apt upgrade` mutations on user devices.
4. **Temporary `trixie` Plymouth pin (Issue #45):**
   - Pin only `plymouth`, `plymouth-themes`, `plymouth-label`, and `libplymouth5` to `trixie` via `90-plymouth-trixie.pref`.
   - Fetch `trixie` over HTTPS with explicit `signed-by=/usr/share/keyrings/debian-archive-keyring.gpg` during `0005-plymouth-trixie.hook.chroot`, then remove `/etc/apt/sources.list.d/trixie-plymouth.list` and its cached lists so the shipped image remains single-suite.
   - Remove the pin and hook once Debian `sid` ships a fixed `plymouth` release.

## 3. Consequences

- **Pros:** Current Linux kernel (`7.3+`), Mesa/Vulkan drivers, and PipeWire without carrying custom backports; continuous security fixes in freshly built images; Plymouth boot stays stable via the scoped pin.
- **Cons:** Rolling `sid` can introduce upstream regressions (mitigated by daily scheduled QEMU boot CI in `.github/workflows/image-boot.yml` and targeted temporary pins like Issue #45).

## 4. Related

- Issue #45 (`plymouth` `sid` crash workaround)
- [ADR-004](ADR-004-console-grade-fluidity.md), [ADR-005](ADR-005-boot-procedural-audio.md), [ADR-007](ADR-007-m1-kiosk-prototype-session.md), [ADR-011](ADR-011-organization-and-product-structure.md)
