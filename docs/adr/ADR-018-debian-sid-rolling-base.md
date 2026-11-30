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
3. **Security update story and trade-offs:**
   - Debian `sid` does **not** have a dedicated Debian Security Team or embargoed security-update pocket (`-security`); upstream fixes land directly in rolling `main` when maintainers upload them.
   - During M1–M3 live-ISO development, rebuilt images pull current signed Debian `sid` packages from `deb.debian.org` on every scheduled/PR image build.
   - Starting at M4 (atomic system layer, ADR-011 / ADR-013), installed systems receive signed, CI-validated immutable OS snapshots rather than unvalidated in-place `apt upgrade` mutations on user devices.
4. **Temporary `trixie` Plymouth pin (Issue #45):**
   - Pin only `plymouth` and `libplymouth5` to `trixie` via `90-plymouth-trixie.pref` (kept in `/etc/apt/preferences.d/` so `plymouth` is not accidentally upgraded to a broken `sid` build).
   - Fetch `trixie` over HTTPS with explicit `signed-by=/usr/share/keyrings/debian-archive-keyring.gpg` (`ca-certificates` is installed by `spheradianos-base.list.chroot` before live hooks run) during `0005-plymouth-trixie.hook.chroot`, assert the downgraded `24.*` version, and remove `/etc/apt/sources.list.d/trixie-plymouth.list` and its cached lists via `trap` so the shipped image remains single-suite.
   - Note that the temporary `trixie`-pinned `plymouth`/`libplymouth5` packages do not subscribe to `trixie-security`; remove the pin and hook as soon as Debian `sid` ships a fixed `plymouth` release.
   - **Hold (amendment, 2026-11-30).** The pin alone did not reach the shipped initramfs: once the trixie source is removed, live-build's binary stage upgraded both packages back to sid. The hook therefore also runs `apt-mark hold plymouth libplymouth5`.
     - **The hold ships in the image.** It cannot be released by a later chroot hook, because the binary stage's upgrade runs after all chroot hooks. On the installed system it changes nothing about updates: without the trixie source there are no 24.x updates anyway, and the hold only stops a silent switch to the crashing sid version.
     - **Exit condition.** Remove the hold, the pin and the hook (`TODO(#45)`) once `sid` ships a `plymouth` whose script plugin checks for a NULL console viewer, or once the image installs `plymouth-label`. Verify it with a boot that shows no crash dump between the KMS switch and the curtain.

## 3. Consequences

- **Pros:** Current Linux kernel (`7.3+`), Mesa/Vulkan drivers, and PipeWire without carrying custom backports; freshly built M1–M3 images receive upstream fixes directly from `sid`; Plymouth boot stays stable via the scoped pin.
- **Cons:**
  - Debian `sid` has no dedicated security team or embargoed-fix channel and is not an officially security-supported stable suite; packages may transiently carry unfixed CVEs or regressions (mitigated by daily scheduled QEMU boot CI in `.github/workflows/image-boot.yml`, minimal package footprint, and planned M4 atomic snapshot gating).
  - The temporarily pinned `trixie` `plymouth`/`libplymouth5` packages receive no `trixie-security` channel until Issue #45 is resolved and the pin is removed.
  - Note: `9010-spheradianos-brush-shell.hook.chroot` only activates `/usr/bin/brush` when explicitly staged via `scripts/build-brush.sh` (keeping `/bin/bash` active when not staged while ADR-017 moves from Proposed to Accepted).

## 4. Related

- Issue #45 (`plymouth` `sid` crash workaround)
- [ADR-004](ADR-004-console-grade-fluidity.md), [ADR-005](ADR-005-boot-procedural-audio.md), [ADR-007](ADR-007-m1-kiosk-prototype-session.md), [ADR-011](ADR-011-organization-and-product-structure.md)
