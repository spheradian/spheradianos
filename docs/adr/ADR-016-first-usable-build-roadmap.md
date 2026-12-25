# ADR-016: Roadmap Reordering: First Usable Build Before Boot Polish

**Date:** 2026-11-23  
**Status:** Proposed. Rewritten on 2026-12-24 around the maintainer's decisions of that day (§2).  
**Author:** Senior Software Architect  
**Approver:** Fábio Mendes (`mendsec`)  
**Confidence:** High  
**Impact:** High  
**Reversibility:** Easy  

## 1. Executive Summary

The innovation in Spheradian is proven only when people use it for real tasks ([PRODUCT-VISION.md](../PRODUCT-VISION.md) §8). We deliver it in five releases, each usable on its own, and in this order:

1. **Real applications** in the compositor, as a window on any Linux desktop (`v0.1.0`).
2. **A daily-use session** that owns the screen (`v0.2.0`).
3. **Domains that isolate** (`v0.3.0`).
4. **A live image** that starts that desktop (`v0.4.0`).
5. **An installable, atomic system** (`v0.5.0`).

Isolation now comes before the atomic system. A phase starts only when the gate of the previous one has passed.

## 2. Context and Problem

- **Nobody can use it yet.** Real clients could connect to the compositor but not be used, there is no release in any repository, and the image boots to a terminal. The desktop starts only with `spheradian.demo=1`.
- **Work is spread over three fronts** (compositor, system, and a niri-based workstation) for one person.
- **The maintainer decided on 2026-12-24:**
  - The desktop is Spheradian's own Smithay compositor from the start, not another compositor used as a bridge. The accepted cost is that the first users arrive later.
  - The fixed desktop of [ADR-019](ADR-019-fixed-desktop-spherical-transitions.md) is the default.
  - Isolation comes before the atomic system.
  - The 2D desktop is drawn with Smithay's renderer. `wgpu` stays for the boot animation and the experimental Sphere.
- **The historical risk of spatial desktops is daily usability, not technology.** Finding out early is cheaper.

## 3. Scope

- **In scope:** the order and gates of milestones M2–M6, their versions, what is deferred, and the usability test protocol.
- **Out of scope:** the design of each item, which lives in its own ADR or issue.

## 4. Options Considered

- **Option A: Keep the milestone order.** The atomic system ships before isolation. People would have to replace their system to try a product whose main promise, trust domains, does not work yet.
- **Option B: Start on niri and replace it later.** It reaches users sooner. Rejected by the maintainer: identity and control matter more than an early date, and niri is GPL-3.0 while Spheradian is Apache-2.0.
- **Option C (Chosen): Own compositor, then isolation, then the image, then installation.** Isolation can be used on an existing Debian or Ubuntu system, without replacing it.

## 5. Decision

### 5.1 Milestones and releases

**Milestone numbers are names, not an order.** They stay as they are, so existing issues and links keep their meaning. The order is the order of this table.

| Release | Milestone | Scope | Gate |
|---|---|---|---|
| `v0.1.0` | **M2** · Real applications | Clipboard, popups, client cursors, move, resize, maximize, close; the fixed 2D desktop with compositor-drawn title strips; a `.deb`. Runs as a window on an existing desktop | `foot`, Firefox and a GTK application open, show menus, copy, paste and resize in an automated CI test. Three outside people install the `.deb` without help |
| `v0.2.0` | **M2** · Daily-use session | A login session with direct DRM/KMS and `libinput`, without `cage`; client windows drawn by the GPU without a CPU copy; taskbar with search and workspaces; the transitions of ADR-019; screen lock; suspend and resume; two monitors; screen sharing with consent; X11 applications through a separate bridge; the proof of concept of ADR-020 and one Wayland connection per container | The maintainer works in it for 10 consecutive working days. Idle cost stays under 1% of a core. A compositor failure returns to the login screen |
| `v0.3.0` | **M5** · Isolation | A launcher that runs each application in its own container, at one of the first three levels of [ADR-020](ADR-020-one-container-per-application.md) (`#13`, `spheradian#24`); one Wayland connection per container, which decides the colour and seal; copy rules between levels; "open in quarantine" | Automated tests show that an application cannot read the files, capture the screen or use the denied network of another. An application that lies about its name does not change colour. An outside person with security experience reviews the design. Usability round 1 is run (§5.3) |
| `v0.4.0` | **M3** · Live system | An image that starts the `v0.3.0` desktop, with browser, Wi-Fi, audio and firmware (`#8`, `#10`); applications as containers, not as system packages (ADR-020); the boot arrival of ADR-019 (`#7`, `#16`) | Works on three real computers, one of them from about 2011–2013. The ADR-014 budgets are measured and fixed |
| `v0.5.0` | **M4** · Installable and atomic | Installer, first boot, image builder, signed updates and rollback (ADR-013, `#11`, `#12`); the other two levels of ADR-020 and updates of application images; SBOM | Install, update and roll back without a terminal. An update interrupted half-way still boots |
| `v1.0.0` | **M6** · Stable and `arm64` | Raspberry Pi 4 and 5 image; complete controller navigation | 60 days with no reported data loss or failed update, no open high-severity security problem, and someone besides the maintainer able to publish a release |

- **Until the `v0.3.0` gate passes, no public text calls a trust domain a security boundary.**
- **Dates** are limits, not estimates. If time runs short, scope is cut and the gate stays. In `v0.2.0`, X11 and the second monitor are cut first; screen lock and GPU drawing are not cut.

### 5.2 Rules for every milestone

- **Versions follow [SemVer 2.0.0](https://semver.org/).** Before `1.0.0`, a minor version is a milestone gate and may break interfaces; a patch version only fixes. `v1.0.0` declares what is stable. A release is a signed tag on `main`, built by CI, with its `CHANGELOG.md` entry.
- **Definition of done.** `ENGINEERING-PLAN.md` §6 applies: logic is written test-first, every gate in CI is green, and the security-impact note is filled in. One concern per pull request.
- **Least privilege by default.** An application, a process or a CI token starts with no access and receives only what its task needs. Each new permission is named in the pull request that adds it, and a test shows what is still denied.

### 5.3 Usability test protocol (round 1, `v0.3.0`)

- **Participants:** 5–8 people, including at least two who are not developers. Fabrintek clients are a natural pool.
- **Tasks, run in the fixed desktop and on a conventional desktop for comparison:**
  1. Open a browser and a terminal, and put them in different workspaces.
  2. Find a file and open it.
  3. Switch between three tasks quickly.
  4. Tell which window belongs to which trust domain.
  5. Do tasks 1–3 with a keyboard only.
- **Measures:** completion, time, errors, the System Usability Scale (SUS) questionnaire, and two direct questions: *"Did this feel new?"* and *"Would you use it every day?"* The task times with transitions on and with reduced motion are compared (ADR-019 §5.4).
- **Output:** a short report in `docs/usability/`, with the issues filed against the next milestone.
- The controller tasks and the question about the boot seam move to the round after `v0.4.0`.

### 5.4 Deferred

| Item | Returns when |
|---|---|
| Immersive Sphere, galaxies and warp | `v0.2.0` passes its gate. Until then they stay in the code as an experimental mode |
| New features in the niri-based workstation | Not planned; it stays as a reference |
| Seamless boot arrival and boot sound | The image starts the real desktop (`v0.4.0`) |
| Command layer on `brush` (ADR-017) | People using `v0.3.0` ask for automation |
| microVM for the quarantine level | `v1.0.0` is out, and the isolation of `v0.3.0` is reviewed and stable (ADR-020) |

## 6. Consequences and Trade-offs

- **Pros:**
  - Each release can be tried without the next one, and the first needs no change of session or system.
  - The main promise, trust domains, is proven before anyone is asked to install a system.
  - The outcome is original, and everything stays under Apache-2.0.
- **Cons:**
  - The first daily-use session depends on a large amount of compositor work by one person. This is the main risk of the plan, and the cut order in §5.1 is the answer to it.
  - The image keeps booting to a terminal until `v0.4.0`.
  - Milestones are worked on out of numerical order.

## 7. Follow-up Actions (manual, after acceptance)

1. Update the GitHub milestone descriptions to §5.1 and create M6. Move `#7` from M2 to M3.
2. Create the `v0.1.0` issues for popups, client cursors, window management and the CI application test.
3. Update the README roadmap, `DISTRO-DESIGN.md` §9 and `PRODUCT-VISION.md` to match §5.1. They point to this ADR until then.

## 8. Related

- [PRODUCT-VISION.md](../PRODUCT-VISION.md), [ENGINEERING-PLAN.md](../ENGINEERING-PLAN.md)
- [ADR-009](ADR-009-gpu-render-levels-and-warmup.md), [ADR-014](ADR-014-hardware-targets-and-budgets.md), [ADR-015](ADR-015-planisphere-2d-presentation.md), [ADR-019](ADR-019-fixed-desktop-spherical-transitions.md)
- ADR-013 (planned): atomic system layer, M4
- [BOOT-EXPERIENCE.md](../BOOT-EXPERIENCE.md) §12 (B-milestones)
