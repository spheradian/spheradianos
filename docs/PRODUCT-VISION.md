# Spheradian: Product Vision

This document says what Spheradian and SpheradianOS are meant to feel like and who they serve. It is the reference that the ADRs implement. Decisions live in the ADRs linked below. This file collects them into one picture and changes only when the vision changes.

> Status: vision stated by the maintainer on 2026-11-23, and revised on 2026-12-25: the sphere exists only in the boot animation. Most of it is **not implemented yet**. Today the desktop is a prototype (v0.0.1), and trust domains are **not** a security boundary until M5.

---

## 1. One sentence

**An operating system that feels like a game console, protects you like something between secureblue and Qubes OS, shows what protects each application on a desktop you already know, and runs on anything from a current laptop to a Raspberry Pi.**

## 2. Four commitments

| Commitment | What it means | Where it is decided |
|---|---|---|
| **Console feel** | Boots straight into the interface; updates happen in the background and cannot break the system; suspend and resume are the normal way to stop; everything works with a game controller and a keyboard as well as a mouse; nothing to configure before you can use it | §3; ADR-002 (zero-prompt boot); ADR-013 (atomic updates, planned); ADR-016 (controller navigation in the first usable build) |
| **Security between secureblue and Qubes OS** | A hardened, immutable, signed base, as in secureblue. Each application in its own container, with the distribution that it recommends or that you choose, and with kernel isolation (namespaces, seccomp, cgroups) instead of a virtual machine. An optional lightweight VM only for the highest-risk level, on hardware that can afford it | §4; ADR-020; ADR-008 (three pillars, reserved); M5 |
| **Nothing to learn, something new** | A fixed desktop with a menu bar, a taskbar and workspaces, the same on every machine. New is what it tells you: a badge on every window that says what really protects it. The sphere is the boot animation, and only that | §5; ADR-019 |
| **Runs on modest and portable hardware** | `amd64` first. Then `arm64`, with Raspberry Pi 4 and 5 as reference boards. Measured budgets for RAM, disk, and frame time, enforced in CI | §6; ADR-014 |

## 3. Console feel

What "feels like a console" means in practice. These are the rules the UI and the system layer are checked against:

1. **No waiting on the system.** From power-on to an interactive frame without a prompt; the boot experience overlaps real work and never extends it (`BOOT-EXPERIENCE.md` §6.2).
2. **Nothing to break.** The base is an image. An update either applies whole or not at all, and the previous image is always one boot away (ADR-013).
3. **Suspend is the off switch.** Resume to the exact workspace and windows you left.
4. **One input is enough.** Every action is reachable with a game controller alone, with a keyboard alone, and with a mouse alone. Pointer gestures are shortcuts, never the only way.
5. **Fullscreen is one key away.** Windows have title strips drawn by the compositor, because that is where trust is shown. [ADR-019](adr/ADR-019-fixed-desktop-spherical-transitions.md) §5.1 says when a strip may hide.
6. **Calm when idle.** No continuous redraw when nothing changes. This also matters for battery and for old hardware.

## 4. Security between secureblue and Qubes OS

| | secureblue | **Spheradian** | Qubes OS |
|---|---|---|---|
| Base system | Hardened, immutable Fedora Atomic image | Hardened, immutable Debian-based image (ADR-013) | Xen hypervisor with template VMs |
| Isolation unit | Application sandboxing (Flatpak, hardening) | **One container per application**, isolated by the kernel (namespaces, seccomp, cgroups v2). The trust domain is its level of protection (ADR-020), M5 | One virtual machine per domain |
| Highest-risk work | Same as other apps | Optional microVM (KVM) for `QUARANTINE`, on capable hardware only | Disposable VMs |
| Hardware needed | Modest | Modest, down to Raspberry Pi | IOMMU, a lot of RAM, x86 only |
| How isolation is shown | Not visible in the UI | **A badge on every window**, with symbol, text and colour, drawn by the compositor | Colored window borders |

The microVM comes after `v1.0.0` (ADR-020). Until M5, no material may call trust domains a security boundary.

## 5. One desktop, and a sphere at boot

- **The desktop is fixed and flat.** A menu bar, a taskbar with search and numbered workspaces, and windows with badges. It is the same design on a current laptop and on a Raspberry Pi 3.
- **The sphere is the boot animation.** It ends by unrolling into the desktop, and does not come back until the next boot.
- **There is no 3D mode and no second presentation.** [ADR-019](adr/ADR-019-fixed-desktop-spherical-transitions.md) records the decision and what it gives up.

## 6. Hardware targets

See ADR-014 for the measured budgets and the reference machines. In short:

- **`amd64`:** the first target. The desktop runs on Smithay's GLES 2 renderer, or on the CPU with Pixman. The boot animation needs a GPU from about 2012 on; anything older gets a simpler one (ADR-009).
- **`arm64`:** the second target, after the first usable build. Raspberry Pi 4 and 5 run the full boot animation (Mesa `v3d`/`v3dv`, Vulkan 1.3 and GLES 3.1). Raspberry Pi 3 gets the simpler one. The desktop is the same on all. Images are SD-card images, not ISOs.
- **RAM:** the minimum and the comfortable amount are set by measurement (ADR-014), not by guesses in this document.

## 7. Who it is for

- People on modest or older machines who still want a modern, safe system.
- People who want strong compartmentalization without Qubes' hardware requirements.
- Clients of Fabrintek who need machines that are hard to break and easy to support (ADR-011).
- People who want a desktop that is new to use, not only new to look at.

## 8. How we will know

The vision is proven only by use. ADR-016 puts a usable build in front of people first. Each commitment above has an observable test:

| Commitment | Test |
|---|---|
| Console feel | Task completion with a controller only; resume time; update applied while in use, then rolled back |
| Security | M5 isolation tests (escape attempts between domains); the compositor-drawn border cannot be spoofed |
| Nothing to learn, something new | Usability sessions in which the same tasks are run here and on a conventional desktop, and in which people say what protects a window |
| Modest hardware | Budgets in ADR-014 pass on the reference machines in CI |
