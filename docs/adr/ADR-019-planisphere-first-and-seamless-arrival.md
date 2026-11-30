# ADR-019: Planisphere First, the Sphere as the Universe of Workspaces, and a Seamless Boot Arrival

**Date:** 2026-11-30  
**Status:** Proposed  
**Author:** Senior Software Architect  
**Approver:** Fábio Mendes (`mendsec`)  
**Confidence:** Medium  
**Impact:** High  
**Reversibility:** Medium  

## 1. Executive Summary

Neither presentation, as currently planned, is likely to reach a wide audience on its own. The immersive Sphere asks people to do their daily work on curved surfaces in a space they fly through. That is the part of 3D desktops that has never survived daily use. The Planisphere (ADR-015) was written as the second presentation, a choice or a fallback. We decide to change which one comes first. We also decide how the boot ends, because the boot is the first thing everyone sees:

- **Planisphere is the default desktop.** People work on flat, crisp windows in a familiar way. Every supported machine runs it, from a current laptop to a Raspberry Pi 3.
- **The sphere becomes the universe of workspaces.** Each galaxy is a workspace. The sphere appears when you manage or switch workspaces, shows galaxies rather than windows, and is gone again when you arrive. The spatial model of ADR-015 (one model, θ, φ, r, galaxies, domains) does not change; only its role does.
- **The immersive Sphere stays, as an option.** Working inside the sphere remains available as an experimental presentation. It leaves the M2 critical path and its quality bar until usability data asks for it.
- **The boot ends exactly where the desktop begins.** The last frame of the boot animation is the first interactive frame of the desktop, and the boot sound ends in the same instant. This is a measured contract with tests (§5.4), not an aim. The boot's sphere is the universe; it unrolls into the chart of the galaxy you arrive in.

## 2. Context and Problem

- **Adoption is a usability problem, not a rendering problem.** Every 3D desktop that got attention (cube workspace switchers, 3D window managers, VR desktops) was used for switching and showing off, not for working. The spatial metaphor survives where it is used for *navigation*; work happens on flat surfaces. ADR-016 already names daily usability as the historical risk.
- **The measured costs point the same way.** The Dash spike in `spheradian/spheradian` (`docs/spikes/dash-2.5d.md`, pending review) measured on one Intel iGPU, at the same window size and present mode:

  | | Mean frame | p95 | Idle CPU, no input |
  |---|---:|---:|---:|
  | Sphere (3D, default scene) | 2.03 ms | 4.63 ms | 23% of a core |
  | Planisphere | 0.38 ms | 0.77 ms | ~0.8% of a core |

  Resident memory was ~106 MiB for both. That figure comes from the `wgpu` driver stack, not from the scene, so the RAM budgets of ADR-014 depend on *which renderer is running all day*, not on 2D vs 3D content.
- **The boot ending is defined against a placeholder.** Since PR #47, the boot is one real-time `wgpu` animation (`spheradian-boot-3d`, 4.55 s authored) that ends by dissolving into the flat obsidian `#050810`, then `foot` + `brush` start on the same colour in another process. The seam is invisible only because the desktop is an empty terminal of the same colour. With a real desktop, the last boot frame and the first desktop frame are different images drawn by different processes, and the current hand-off (a signal file polled every 50 ms, then process start) leaves a gap of unknown length.
- **The sound outlives the picture.** The arrival audio is started on frame 0 by spawning `aplay` with a 25 ms buffer, without measuring the real output latency, and is authored to run 0.65 s past the end of the visual dissolve. Nothing measures the offset between what is heard and what is seen.
- **The boot sequence still extends the boot.** `spheradian-handoff-launch` waits for the whole authored animation before it starts the session, which conflicts with `BOOT-EXPERIENCE.md` §6.2 ("the splash never extends the boot") and §5.4 ("session start does not wait for the show").

## 3. Scope

- **In scope:** which presentation is the default; the role of the sphere in the session; the end of the boot sequence (visual, sound, input, failure, and reduced motion); how the seam is measured; amendments to ADR-009, ADR-014, ADR-015, ADR-016, `BOOT-EXPERIENCE.md`, and `PRODUCT-VISION.md`.
- **Out of scope:** pixel-level design of the chart and the universe view (tuned in `spheradian/spheradian`); the boot's earlier acts (Ignition to Sphere Entry), which keep their design; audio timbre and score (they keep `BOOT-EXPERIENCE.md` §3 and Appendix B), except for when the sound ends.

## 4. Options Considered

- **Option A: Keep ADR-015 as written.** The Sphere is the default where the GPU allows it, and Planisphere is a choice or a fallback. The innovation is strongest, but it is shown on the surface people are least likely to keep using. It also keeps two presenters at the same quality bar.
- **Option B: A conventional 2D desktop, with the sphere only as branding in the boot.** This is the easiest to adopt, but it is "just another desktop", which ADR-015 §5.6 point 2 rejects.
- **Option C: A 2.5D dashboard presenter.** Measured in the Dash spike, and rejected there: it needs the same GPU stack as the Sphere, costs about 3x the Planisphere per frame, and flattens galaxies into lists, so it is not a projection of the model.
- **Option D (Chosen): Planisphere for work, the sphere for the universe of workspaces, one model, and a boot that lands on the first desktop frame.**

## 5. Decision

### 5.1 Three levels of one model

| Level | What you see | When | Renderer |
|---|---|---|---|
| **Work** (default) | The Planisphere of the current galaxy: flat windows, crisp text, the focused window large or fullscreen (`PRODUCT-VISION.md` §3 rule 5), compositor-drawn trust-domain borders | Almost all the time | Planisphere presenter (Smithay GLES 2, or Pixman) |
| **Galaxy** | The whole chart of the current galaxy: every window at its projected place, as in ADR-015 §5.1 | One action away (a key, a controller button, a pointer gesture) to find or arrange windows | Same |
| **Universe** | The sphere: every galaxy (workspace) on its surface, with its name, a live thumbnail of its focused window, and its trust-domain composition shown as coloured, patterned arcs | When creating, switching, renaming or reordering workspaces, or moving a window to another one | Same in v1: the globe drawn as a projected lattice, as the Mini-Globe and the 2D splash already do. A `wgpu` 3D universe at render level `medium` and above is a later enhancement |

- **One model, still.** Windows keep (θ, φ, r) inside their galaxy, and galaxies keep their centres in the universe (ADR-015 §5.3: nothing is stored per presentation). The work level may lay windows out conventionally (fullscreen, side by side); the galaxy and universe levels always show the model.
- **Switching workspaces without opening the universe.** Shoulder buttons, `Super`+arrows, or a three-finger swipe move to the next galaxy. The chart slides along the great circle between the two galaxies in at most 250 ms, and the move is instant under reduced motion.
- **Input.** The universe opens with `Super`, the controller's View (Select) button, a pinch-out, or the Mini-Globe, which becomes the button for this view. The stick or arrows turn the globe, South (A) enters a galaxy, and East (B) returns. Every action works with a controller alone, a keyboard alone, and a pointer alone (`PRODUCT-VISION.md` §3 rule 4). The rail-and-discrete-actions navigation model measured in the Dash spike is the reference for this.
- **Why v1 draws the universe in 2D.** It runs on every machine, including the Pixman path, and adds no driver memory to the session. A `wgpu` universe would keep a second GPU stack resident for a view that is open for seconds at a time. ADR-014's 150 MiB Planisphere budget leaves no room for that.

### 5.2 The immersive Sphere

- Kept as `spheradian.presentation=sphere` and as a user setting, labelled experimental.
- Not part of M2. It has no usability or budget gate until it is revisited with data from usability round 1 (ADR-016 §5.3).
- The code is not deleted. Curved window meshes, flight and warp stay where they are. New work on them waits for that data.

### 5.3 The boot arrival

The boot keeps its acts up to the moment of entering the sphere (`docs/BOOT-CONTINUUM.md`). Its ending changes:

- **The boot's sphere is the universe.** After the camera crosses the membrane, the dome does not dissolve into an empty colour. It **unrolls into the chart of the galaxy you arrive in**: the last session's galaxy after a resume or restart, or the Prime galaxy on first boot. This is the transition ADR-015 §5.3 already describes for a live switch, used once at boot.
- **The arrival frame.** `T_arrive` is the instant at which motion stops and the desktop is interactive. The frame shown at `T_arrive` **is** the first frame of the work level. It is not an imitation of it.
- **One owner of the seam.** The compositor (`spheradian`, the M2 Smithay session) owns the clock, the arrival frame, and the last crossover:
  1. The compositor starts first and renders the real desktop underneath from the start. The session is ready before the show ends.
  2. The boot animation runs as a client on a compositor-provided boot layer above the desktop. It stays a separate process, so a crash in the show cannot take the session down (ADR-009).
  3. The compositor gives the animation the timeline's origin and `T_arrive`, both on `CLOCK_MONOTONIC` and derived from page-flip (vblank) timestamps, not from process start.
  4. The animation converges geometrically on the chart. Over the last 150–250 ms the compositor cross-fades from the boot layer to the desktop, with nothing in between, so residual differences between renderers are never seen as a cut. There is no blank frame, no colour hold, and no second modeset.
- **Timing is earned, not fixed.** The acts before the final one loop while the system is not ready (`BOOT-EXPERIENCE.md` §6.2). The final act (entry, unroll, cross-fade; about 1.8 s, tuned by ear) starts when the compositor reports the desktop ready to present. No minimum display time is added.
- **The sound ends at `T_arrive`.** The sound is scheduled against the same clock:
  - The arrival chord lands on the release (the start of the unroll), and its decay reaches silence (at or below −60 dBFS) at `T_arrive`. No tail continues into the desktop. Today's 0.65 s of sound after the picture ends is removed.
  - The synth schedules samples by the device's reported output delay (ALSA `snd_pcm_delay`, or PipeWire's latency), not by the moment the process was spawned.
  - If the audio output is not ready at least one output latency before the final act starts, the boot sound is **skipped whole**. It never starts late or mid-phrase.
  - The sound's earlier acts follow the same rule: they play only when they can be on time, otherwise only the final phrase sounds.
- **Input during the arrival.** Any key, button, or pointer press skips to `T_arrive`. The picture cross-fades to the desktop and the sound fades out over the same 150 ms, so both still end together. The press is then delivered to the desktop.
- **Reduced motion** (`spheradian.motion=reduced`): a still frame of the sphere cross-fades into the arrival frame in 300 ms. If sound is enabled, only a short chord plays, and its decay also ends at `T_arrive`.
- **Every tier ends the same way.** On tier 3, the earlier acts are the `wgpu` 3D animation. On tier 2, they are the 2D sequence (Plymouth, then a CPU-drawn lattice). The arrival frame is always drawn by the Planisphere presenter, so the ending is identical on every machine.
- **Failure.** If the boot layer crashes, stalls, or misses `T_arrive` by more than one frame, the compositor cross-fades to the desktop at once and fades the sound over the same interval. `BOOT-EXPERIENCE.md` §7 still applies: a failure in the boot chain ends in readable text.

### 5.4 How "imperceptible" is measured

Each item is an automated test unless marked otherwise:

| What | Pass when | How |
|---|---|---|
| No discontinuity at the seam | No blank or held frame between the release and `T_arrive` + 500 ms. The pixel difference between the frames on either side of each step of the cross-fade is not larger than the largest difference between consecutive frames in the 200 ms before it | In CI: the compositor's test build records every presented buffer. On reference hardware: DRM CRCs per vblank (`debugfs`), where the driver supports them |
| No dropped frames | Every vblank from the release to `T_arrive` + 500 ms presents a new frame (target: zero misses; at most one on R1/R2) | Page-flip timestamps |
| The arrival frame is the desktop | The frame at `T_arrive` matches an independently rendered first desktop frame within ±2/255 per channel | Golden comparison in the compositor's test build |
| Sound and picture end together | The audio envelope reaches −60 dBFS within ±20 ms of `T_arrive`, and the chord's onset is within ±20 ms of the release frame. These are far tighter than the broadcast detectability limits (ITU-R BT.1359: sound early by more than about 45 ms, or late by more than about 125 ms) | QEMU with a captured audio device (`-audiodev wav`) and frame timestamps from the compositor log; on hardware, a loopback capture |
| Skipping is clean | After an injected key press, the picture and the sound both end within 150 ms ± 20 ms | Same capture |
| People do not notice | In usability round 1: "Did you notice the moment the startup ended and the desktop began?" | ADR-016 protocol (manual) |

### 5.5 Selection and switches

- `spheradian.presentation=planisphere|sphere|auto`. The default and `auto` now mean **Planisphere**. `sphere` selects the experimental immersive presentation where render levels allow it.
- ADR-009 render levels now govern the boot animation (tier 3) and, later, the `wgpu` universe view. The ADR-015 §5.5 selection table is replaced: Planisphere everywhere, on the best 2D renderer available, with GLES 2 preferred and Pixman as the fallback.

## 6. Consequences and Trade-offs

- **Pros:**
  - The default experience is familiar enough to adopt and runs on every supported machine.
  - The innovation is shown where it works best: organizing and moving between contexts, trust domains always visible, and controller navigation.
  - One presenter carries the quality bar in M2 instead of two.
  - The idle cost and RAM budgets of ADR-014 are met by the presenter that runs all day.
  - The boot ending becomes identical on every tier. The seam is owned by one process and verified by tests.
  - M2 gets simpler: the session's renderer is the 2D one, which is also the one ADR-014 can check in CI without a GPU.
- **Cons:**
  - The default no longer shows the sphere all the time, so the brand rests on the boot, the universe view, and the transitions. Usability round 1 must check that people still find the product new (ADR-015 §5.6 point 2).
  - The compositor must provide a boot layer and drive the boot clock. That is M2 work that `cage` cannot do. Until M2, the current `cage` hand-off keeps its known gap.
  - Scheduling sound by the reported device delay is more complex than spawning `aplay`, and it needs PipeWire or ALSA timing in the image early.
  - The immersive Sphere loses momentum, and may never return as the default.
- **Amends** (the documents are updated once this ADR is accepted; until then they point here):
  - **ADR-015:** Planisphere is the default, not a choice or a fallback (§1, §5.5).
  - **ADR-016:** In M2, "hosting real Wayland applications on the sphere" becomes "in the Planisphere". "Minimal Planisphere" becomes "Planisphere as the default, with a minimal universe view". The **seamless arrival** (§5.3, §5.4: visual and sound) moves back into M2 from M3, because the 2D arrival removes most of the cost that moved B4 out. The immersive Sphere leaves M2.
  - **ADR-009:** Render levels apply to the boot animation and the optional `wgpu` universe view.
  - **ADR-014:** The "Session RAM, Sphere" budget applies only to the experimental presentation. The Planisphere budget is the default session budget.
  - **`BOOT-EXPERIENCE.md`:** §1 (the viewer arrives in the chart of a galaxy of the universe, not inside the sphere), §3 (the Unfold row), §5 (the compositor owns the seam), §12 (B4 and B5 targets).
  - **`docs/BOOT-CONTINUUM.md`:** the dissolve act ends in the unroll and the arrival frame. `boot-handoff.json` gains the arrival contract (the chart's projection parameters, `T_arrive`, and the cross-fade length).
  - **`PRODUCT-VISION.md`:** §2 and §5, which call the spherical desktop "the main presentation".

## 7. Security and Compliance

- The boot layer is a compositor-owned surface. Ordinary clients cannot create it, cover it, or imitate it. Only the boot animation, started by the session unit, may attach to it, and only before the first arrival.
- Trust-domain borders are drawn by the compositor at every level, including thumbnails in the universe view. The anti-spoofing tests of ADR-015 §7 apply to all three levels.
- The audio scheduler runs unprivileged and outside the compositor's critical path, as in ADR-005. A late or failing sound is skipped, and it never blocks the arrival.

## 8. Open Questions

1. The name of the universe view in the interface ("Universe", "Cosmos", or another word).
2. Should resume from suspend play a short version of the arrival (unroll only, with no sound), or nothing?
3. Is the arrival sound on by default when the system is not muted? This is `BOOT-EXPERIENCE.md` §13 question 4, still open.
4. The exact length of the final act and the cross-fade, which are tuned by ear and by eye within §5.4's limits.
5. Does a galaxy carry a default trust domain, so that creating a workspace is also choosing a domain?

## 9. Related

- [ADR-005](ADR-005-boot-procedural-audio.md), [ADR-009](ADR-009-gpu-render-levels-and-warmup.md), [ADR-014](ADR-014-hardware-targets-and-budgets.md), [ADR-015](ADR-015-planisphere-2d-presentation.md), [ADR-016](ADR-016-first-usable-build-roadmap.md)
- [BOOT-EXPERIENCE.md](../BOOT-EXPERIENCE.md) §1, §3, §5, §6.2, §8, §12; [BOOT-CONTINUUM.md](../BOOT-CONTINUUM.md)
- [PRODUCT-VISION.md](../PRODUCT-VISION.md) §2, §3, §5
- `spheradian/spheradian`: `docs/spikes/dash-2.5d.md` (Dash spike measurements, pending review)
- ITU-R Recommendation BT.1359, *Relative timing of sound and vision for broadcasting*
