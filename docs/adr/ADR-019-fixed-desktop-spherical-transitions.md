# ADR-019: A Fixed Workstation Desktop, Spherical Transitions, and a Seamless Boot Arrival

**Date:** 2026-11-30  
**Status:** Accepted (2026-12-24, by the maintainer, including the interface colours of §5.6). Reviewing the Dash spike and repeating its measurements on the ADR-014 reference machines (§2) follow acceptance. Amended 2026-12-25: the title strip of an application with its own title bar may hide (§5.1).  
**Author:** Senior Software Architect  
**Approver:** Fábio Mendes (`mendsec`)  
**Confidence:** Medium  
**Impact:** High  
**Reversibility:** Medium  

## 1. Executive Summary

Spheradian promises productivity first, with quality, speed and security. Neither presentation as currently planned delivers that on its own:

- The immersive Sphere asks people to work on curved surfaces in a space they move through.
- The Planisphere of ADR-015 asks them to work on a projected chart.

Both turn the spatial idea into something the user has to operate. The spatial idea belongs in the motion.

We decide:

- **The desktop is fixed and conventional.** It is a workstation desktop:
  - a menu bar;
  - a taskbar with search, numbered workspaces, and the open windows;
  - windows with title strips drawn by the compositor, which show the trust domain;
  - a file manager whose properties show domain and access control.

  People already know how to use every part of it. This is the 2D presentation of ADR-015 and the default on every machine.
- **The sphere lives in the transitions.** Each workspace is a face of one sphere. Switching workspaces, opening, minimizing and restoring windows, and the arrival from boot move along spherical paths. A transition shows where something went. It is never a control, never a place to navigate, and never a reason to wait.
- **No universe view and no galaxy map.** Nothing in the default desktop asks the user to steer a sphere or read a chart to get work done.
- **The immersive Sphere stays, as an experimental option**, outside the M2 critical path.
- **The boot ends exactly where the desktop begins.** The last frame of the boot animation is the first interactive frame of the desktop, and the boot sound ends in the same instant. This is a measured contract (§5.4).

## 2. Context and Problem

- **Adoption is a usability problem, not a rendering problem.** 3D desktops that got attention (cube workspace switchers, 3D window managers, VR desktops) were used for switching and showing off, not for working. Where the spatial metaphor survived, it survived as motion that explains a change, not as a surface to work on. ADR-016 already names daily usability as the historical risk.
- **Time is the product.** A transition that delays input, or a view the user must steer before reaching a window, costs time on every use. Over a working day that cost is larger than any visual gain.
- **The measured costs point the same way.** These numbers are **provisional**. They come from the Dash spike in `spheradian/spheradian` (`docs/spikes/dash-2.5d.md`), which is not yet pushed or reviewed. Method: release builds, a 1366×840 window, `Mailbox` present mode (uncapped, so the frame interval is the cost of a frame), an Intel Alder Lake iGPU with Mesa Vulkan under X11, and the median of three 10 s runs after a 1 s warm-up. Idle CPU is the CPU time over 10 s without input, starting 3 s after launch. Every figure in this table, including the Sphere's 23% and the rejection of Option C, is provisional until those repetitions are done. The decision does not rest on the exact figures, so the spike review and the repeated measurements on the reference machines of ADR-014 happen after acceptance. If they contradict the order shown here, this ADR is reopened:

  | | Mean frame | p95 | CPU with no input, default settings | CPU with no input, reduced motion |
  |---|---:|---:|---:|---:|
  | Sphere (3D, default scene) | 2.03 ms | 4.63 ms | 23% of a core (code rain animates) | ~0.7% of a core |
  | Planisphere (2D) | 0.38 ms | 0.77 ms | ~0.8% of a core | not measured (nothing animates by default) |
  | Dash (2.5D, provisional) | 1.26 ms | 3.92 ms | 27% of a core (core light animates) | 0%, no frames |

  Resident memory was ~106 MiB for both, set by the `wgpu` driver stack rather than by the scene. A presenter that runs all day and draws nothing when still is the one ADR-014 can afford.
- **The boot ending is defined against a placeholder.** Since PR #47 the boot is one real-time `wgpu` animation (`spheradian-boot-3d`, 4.55 s authored). It ends by dissolving into the flat obsidian `#050810`, and then `foot` + `brush` start on the same colour in another process.
  - The seam is invisible only because today's desktop is an empty terminal of the same colour.
  - With a real desktop, the last boot frame and the first desktop frame are different images drawn by different processes.
  - The current hand-off (a signal file polled every 50 ms, then a process start) leaves a gap of unknown length.
- **The sound outlives the picture.** The arrival audio is started on frame 0 by spawning `aplay` with a 25 ms buffer, without measuring the real output latency. It is authored to run 0.65 s past the end of the visual dissolve, and nothing measures the offset between what is heard and what is seen.
- **The boot sequence still extends the boot.** `spheradian-handoff-launch` waits for the whole authored animation before it starts the session. That conflicts with `BOOT-EXPERIENCE.md` §6.2 ("the splash never extends the boot") and §5.4 ("session start does not wait for the show").

## 3. Scope

- **In scope:**
  - the default desktop and the role of the sphere;
  - the transitions: which ones exist, their timing budgets, and their rules;
  - the end of the boot sequence: visual, sound, input, failure, and reduced motion;
  - how the seam and the transitions are measured;
  - amendments to ADR-005, ADR-007, ADR-009, ADR-014, ADR-015, ADR-016, `BOOT-EXPERIENCE.md`, `BOOT-CONTINUUM.md`, and `PRODUCT-VISION.md`.
- **Out of scope:**
  - pixel-level design of the desktop, tuned in `spheradian/spheradian`;
  - the boot's earlier acts, Ignition to Sphere Entry, which keep their design;
  - audio timbre and score, which keep `BOOT-EXPERIENCE.md` §3 and Appendix B, except for when the sound ends.

## 4. Options Considered

- **Option A: Keep ADR-015 as written.** The Sphere is the default where the GPU allows it, and the Planisphere is a choice or a fallback. Work happens on the surface people are least likely to keep using.
- **Option B: The Planisphere chart as the default.** It is flat and cheap, but still asks the user to read and steer a projection to find windows.
- **Option C: A 2.5D dashboard presenter.** Measured in the Dash spike and rejected (the figures are provisional; see §2): it needs the same GPU stack as the Sphere, costs about 3x the Planisphere per frame, and flattens workspaces into lists.
- **Option D: A conventional desktop with the sphere as boot branding only.** It is the easiest to adopt, but nothing would be new after the first minute.
- **Option E (Chosen): A fixed workstation desktop, with the sphere expressed as the geometry of its transitions and of the boot arrival.**

## 5. Decision

### 5.1 The desktop

| Part | What it does | Where the spherical model shows |
|---|---|---|
| **Menu bar** (top) | System menu, the focused application's menus, its badge where its title strip may hide, and status: network, clipboard, updates, clock | — |
| **Taskbar** (bottom) | Search (apps, files, commands; `spheradian-core` `search`), numbered and named workspaces with their domain mix, the open windows of this workspace with their domain seal, battery | Workspaces are faces of one sphere. Their order on the taskbar is their order around it |
| **Windows** | Normal application windows: move, resize, maximize, snap to halves, fullscreen on request. Every title strip is drawn by the compositor and carries the trust-domain colour, seal pattern, and badge. It is always visible, except where the rule below lets it hide. **The client never writes into the badge and seal region.** Its title and `app_id` go in a separate, clipped region with a fixed style. The compositor strips control and bidirectional-override characters, escapes text that imitates a badge (bracketed domain names, `//` separators, lookalike glyphs), and limits the title to 80 characters. A compositor-drawn footer shows domain, network and clipboard state. **Fullscreen keeps a trust indicator:** a compositor-drawn edge in the window's domain colour and seal pattern stays on screen, the alert band stays above the window, and `Super` (or the controller's View button) reveals the title strip and taskbar over it. The client cannot cover or draw any of these. `Super` and View are reserved by the compositor: they are never forwarded to clients, and a client cannot capture them through a keyboard-shortcuts inhibitor or a grab | Open, minimize and restore follow a short arc (§5.2) |
| **File manager and properties** | Places by domain (Vault, Quarantine, and so on). Properties show the trust domain, the file's origin, and its access control, such as network for the app that opens it, and copying to other domains | — |
| **System alerts** | A reserved band drawn by the compositor, which applications cannot draw over or imitate. Alerts are told apart by shape and text (hazard stripes), never by red alone, because red is the disposable domain's colour | — |

- **The strip may hide where it would be a second title bar.** Some applications, such as Firefox, insist on a title bar of their own.
  - **The compositor decides, and a strip is visible unless its rule allows hiding.** The strip of a window may hide only if both hold: the window has a title bar of its own, and the compositor's rule allows it. The rule allows windows with the `NO ISOLATION` badge (ADR-020), which promises no protection. Until applications run in containers, that is every window, Firefox included. For any other badge the strip stays, whatever the application asks for. Applications in containers therefore keep a visible strip. Whether it may hide on some of them, such as Firefox, is settled with `v0.3.0`. That needs a list that the compositor owns and an identity that the launcher gives, never the `app_id`.
  - Where it may hide, it does so by default, and the application gets its row. The user can choose to keep it always visible.
  - The compositor shows it for 2 s whenever the window comes to the front, when the pointer rests at the window's top edge for 150 ms, and as long as `Super` is held. On a window without room above it, such as a maximized one, the strip lies over the content, so there the pointer alone does not bring it. It appears and disappears without motion, so reduced motion changes nothing.
  - While it is hidden, the domain edge around the window and the domain seal in the taskbar stay on screen. While that window has the keyboard, the menu bar also shows its badge, with symbol and text.
- **One model, still.** Workspaces are the galaxies of `spheradian-core`, and windows keep their record there. The window's (θ, φ, r) coordinates no longer set its place on screen. They are used only by the experimental Sphere and to compute transition paths.
- **Controller and keyboard** (`PRODUCT-VISION.md` §3 rule 4):
  - The controller's shoulder buttons and `Super`+`[`/`]` move between workspaces, and `Super`+`1…9` jumps to one.
  - Search is one key away, and every menu, taskbar item and dialog is reachable by focus order.
  - Focus is always visible, drawn as corner brackets.

### 5.2 The spherical transitions

Transitions are feedback. They show where a window or a workspace went. They are not a control and never delay work.

| Transition | Budget | Path |
|---|---:|---|
| Switch workspace | 160 ms | Both workspaces turn about one vertical axis, as neighbouring faces of the sphere, in the direction of their order |
| Open or restore a window | 140 ms | Rises from its taskbar slot along a short arc to its place |
| Minimize | 120 ms | Returns along the same arc into its own taskbar slot |
| Maximize, snap, unmaximize | 120 ms | Straight interpolation of the frame; no spherical path, because the window does not change place in the model |
| Arrival from boot | about 1.8 s, once per boot | §5.3 |

Rules, each with a test (§5.4):

1. **The action happens at frame 0.** The new workspace or window has focus and receives input from the first frame. The motion only shows the change that already happened.
2. **Interruptible at any frame.** A new action cancels the running transition and starts from the current on-screen state, never from the end of the old one.
3. **No transition is longer than 180 ms**, except the boot arrival, which any input skips. Its closing cross-fade is 150–250 ms when it ends normally, and exactly 150 ms when it ends early by a skip, an alert or a failure. Under reduced motion it is 100 ms in every case, normal or early.
4. **No idle animation.** When nothing changes, nothing is drawn. The only idle frames are damage-driven updates of visible state: the clock once a minute, and a status item (network, battery, updates) when its value actually changes.
5. **Reduced motion is instant.** With `spheradian.motion=reduced`, every transition in this table is a single-frame cut. To keep the change visible, the destination (the workspace number or the window's taskbar slot) gets a static outline that stays until the next input, with no motion, so removing it never needs a timer frame. The boot arrival is the only exception: it keeps the 100 ms cross-fade of §5.3, because a cut there would be the seam this ADR removes.
6. **Cheap on every renderer.** Paths are 2D transforms of surfaces the compositor already has (translation, scale, a perspective tilt), so they run on Smithay's GLES 2 renderer. On Pixman, transitions without perspective fall back to translation and scale.

### 5.3 The boot arrival

The boot keeps its acts up to the moment of entering the sphere (`docs/BOOT-CONTINUUM.md`). Its ending changes:

- **The boot's sphere unrolls into the desktop.** After the camera crosses the membrane, the dome does not dissolve into an empty colour. It unrolls into the desktop of the workspace you arrive in: the last session's workspace after a restart, or workspace 1 on first boot.
- **The arrival frame.** `T_arrive` is the instant at which motion stops and the desktop is interactive. The frame shown at `T_arrive` **is** the first frame of the desktop, not an imitation of it.
- **One owner of the seam.** The compositor (`spheradian`, the Smithay session) owns the clock, the arrival frame, and the final crossover:
  1. Until the compositor's first frame, Plymouth owns the screen and shows the obsidian `#050810` curtain (`BOOT-EXPERIENCE.md` §5, ADR-002), and `boot-watch` keeps reporting failures as text. The compositor then takes the display in the mode already set, with no second modeset, following `BOOT-EXPERIENCE.md` §5 (`plymouth deactivate`, then `plymouth quit --retain-splash` after its first frame). Its first boot-layer frame is that same curtain colour, and the Ignition act starts from it. The compositor renders the real desktop underneath from the start, so the session is ready before the show ends.
  2. The compositor itself starts the boot animation as a separate process, so a crash in the show cannot take the session down (ADR-009). The animation draws on a compositor-provided boot layer above the desktop. Only this process can reach that layer (§7).
  3. The compositor gives the animation the timeline's origin and `T_arrive`, both on `CLOCK_MONOTONIC` and derived from page-flip (vblank) timestamps, not from process start.
  4. The animation converges geometrically on the desktop, and over the last 150–250 ms of a normal arrival (exactly 150 ms for an early ending, §5.2 rule 3) the compositor cross-fades from the boot layer to the desktop, so residual differences between renderers are never seen as a cut. There is no blank frame, no colour hold, and no second modeset.
- **Time to interactive.** The system is ready, and the desktop runs underneath, before the final act starts, so the show never delays the boot itself (`BOOT-EXPERIENCE.md` §6.2). What it can delay is the first input that reaches an application. That delay is at most 150 ms after the first key, button or touch: the press skips the arrival and is consumed, and the next one reaches the desktop. With no input at all, it is the length of the final act (about 1.8 s), which only matters to someone who is not yet typing.
- **Timing is earned, not fixed.** The acts before the final one loop while the system is not ready (`BOOT-EXPERIENCE.md` §6.2). The final act (entry, unroll and cross-fade, about 1.8 s, tuned by ear) starts when the compositor reports the desktop ready to present. No minimum display time is added.
- **The sound ends at `T_arrive`.**
  - The arrival chord lands on the release, at the start of the unroll. Its decay reaches silence (at or below −60 dBFS) at `T_arrive`, so no tail continues into the desktop. Today's 0.65 s of sound after the picture ends is removed.
  - The synth schedules samples using the output delay the device reports (ALSA `snd_pcm_delay`, or PipeWire's latency), not from the moment the process was spawned.
  - If the audio output is not ready at least one output latency before the final act starts, the boot sound is **skipped whole**. It never starts late or in the middle of a phrase.
- **Input during the arrival.** Any key, button or pointer press skips to `T_arrive`. The picture cross-fades to the desktop and the sound fades out over the same 150 ms, so both still end together. The skipping press is **consumed**: it is never delivered to the desktop, because the user could not see what was under it. Nothing typed before the desktop is fully visible reaches an application:
  - **Keys pressed during any closing fade are dropped too.** This holds for every path that ends the arrival early: a skip, an alert (§5.3, system alerts) or a boot-layer failure. Each fade lasts at most 150 ms, or 100 ms under reduced motion. Input goes to an application only from `T_arrive`, the first frame at which the desktop, the focused window and its trust-domain title strip are fully visible. Nothing is held back and replayed later, so nothing typed blind, such as a password, can land in a window the user has not seen.
  - **Focus is fixed by the compositor until `T_arrive`.** It is the window that had focus when the last session ended, or none on first boot. A window that asks for focus during the arrival gets it only after `T_arrive`, and only through the normal focus rules.
  - **`Esc` is the exception.** It skips too, and it also opens the boot details view (`BOOT-EXPERIENCE.md` §7 rule 3 and §8), so diagnostics stay one key away in every phase.
  - **Consumed means the whole input, for every kind of input.** For a key, a pointer button, a controller button, or a touch, the matching release, any auto-repeat, and any motion while held are dropped too, until that input is released. A scroll or axis event that skips the arrival is dropped with the rest of its gesture. No release without a press, no repeat stream, and no button still held reaches the desktop after `T_arrive`.
  - **Modifiers keep working.** If the skipping press is a modifier (Shift, Ctrl, Alt, AltGr), only its press and release events are dropped. The compositor's keyboard state still counts it as held, and the focused window receives that modifier state, so Shift held through the skip still makes an `a` typed after `T_arrive` an `A`. `Super` stays compositor-only (§5.1): held through the skip, it is never reported to the client.
  - **The boot layer never takes focus.** It receives no keyboard, pointer or controller focus at any time. During the arrival the compositor handles every input event itself: it skips the arrival, or opens the details view on `Esc`. A stalled or crashed boot client therefore can never hold input.
- **Reduced motion.** A still frame of the sphere cross-fades into the arrival frame in 100 ms, the one exception named in §5.2 rule 5. This is the only arrival cross-fade shorter than the normal 150–250 ms, and the §5.4 seam tests use 100 ms under reduced motion and 150 ms otherwise. If sound is enabled, only a short chord plays, and its decay also ends at `T_arrive`.
- **Every tier ends the same way.** On tier 3 the earlier acts are the `wgpu` 3D animation; on tier 2 they are the 2D sequence. The arrival frame is always the desktop drawn by its own renderer, so the ending is identical on every machine.
- **System alerts stay on top.** The system alert band (§5.1) is stacked above the boot layer. An alert raised during the arrival also ends it at once, through the same 150 ms cross-fade, so the alert is seen in context on the desktop.
- **Failure.** There are two kinds, and each has its own path:
  - **The boot layer fails while the desktop is ready.** It crashes, stalls, or misses `T_arrive` by more than one frame. This only affects how the arrival looks, so the compositor cross-fades to the desktop at once and fades the sound over the same interval.
  - **The system fails.** A boot-critical unit fails, the watchdog fires, or the compositor cannot present the desktop. This is a failure of the boot chain, and `BOOT-EXPERIENCE.md` §7 applies: the arrival never starts or is abandoned, and the boot ends in readable text.

### 5.4 How "imperceptible" and "never in the way" are measured

Each item is an automated test unless marked otherwise.

| What | Pass when | How |
|---|---|---|
| No seam from Plymouth to the boot layer | Between Plymouth's last curtain frame and the boot layer's first frame there is no blank frame, no mode change, and no frame that is not the `#050810` curtain | CI: a screenshot of the guest at every vblank from the KMS switch onwards, and the compositor test build's record of its first presented buffers. Reference hardware: DRM CRCs per vblank (`debugfs`), where the driver supports them |
| No seam at the boot arrival | No blank or held frame between the release and `T_arrive` + 500 ms. The pixel difference across each step of the cross-fade is not larger than the largest difference between consecutive frames in the 200 ms before it | CI: the compositor's test build records every presented buffer. Reference hardware: DRM CRCs per vblank (`debugfs`), where the driver supports them |
| The arrival frame is the desktop | The frame at `T_arrive` matches an independently rendered first desktop frame within ±2/255 per channel | Golden comparison in the compositor's test build |
| Sound and picture end together | The audio envelope reaches −60 dBFS within ±20 ms of `T_arrive`. The chord's onset is within ±20 ms of the release frame. Both are far tighter than broadcast detectability (ITU-R BT.1359: sound early by more than about 45 ms, or late by more than about 125 ms) | QEMU with a captured audio device (`-audiodev wav`) and frame timestamps from the compositor log; on hardware, a loopback capture |
| Time to interactive | From the moment the compositor reports the desktop ready: with a key pressed at any point of the final act, the second key reaches the focused window within 150 ms ± 20 ms of the first (100 ms under reduced motion). With no input, `T_arrive` comes within the final act's length plus 20 ms | Compositor input log and page-flip timestamps |
| Skipping is clean | After an injected key press, picture and sound both end within 150 ms ± 20 ms (100 ms ± 20 ms under reduced motion), and the press reaches no client. An injected `Esc` also opens the boot details view | Same capture, plus the compositor input log |
| Alerts are never hidden | A system alert injected during the arrival is visible above the boot layer in the next frame, and the arrival ends within 150 ms ± 20 ms (100 ms ± 20 ms under reduced motion) | Compositor test build: recorded frames |
| Nothing typed blind reaches an app | Keys pressed during the closing fade reach no client, whether the arrival ended by a skip, by an injected alert, or by killing the boot client (`SIGKILL`). The first key pressed after `T_arrive` reaches the focus target, whose title strip is visible in that frame | Compositor input log and recorded frames |
| Focus stays put during the arrival | A window that asks for focus during the arrival receives no key before `T_arrive`, and does not hold focus at `T_arrive` unless the normal focus rules give it focus | Compositor input log |
| Modifiers survive the skip | Shift-down skips the arrival and stays held; `a` typed after `T_arrive` reaches the focused window as `A`. A `Super` held through the skip is never reported to the client, consistent with §5.1 | Compositor input log |
| A crashed boot layer leaves no gap | The boot client is killed (`SIGKILL`) mid-arrival: no blank or held frame, and the desktop is fully shown within 150 ms ± 20 ms (100 ms ± 20 ms under reduced motion) | Compositor test build: recorded frames |
| No stray input events | After a held key, pointer button, controller button, or touch skips the arrival, the desktop receives neither its release nor any repeat or motion. A scroll gesture that skips the arrival delivers none of its later steps | Compositor input log |
| Only the session locks and asks for passwords | An application cannot bind `ext-session-lock-v1`, and a fake lock screen drawn by an application cannot cover the domain chrome or the alert band. Keys pressed before the real lock surface or an authentication prompt is fully visible reach no client, and later keys reach it in order | Compositor test build: protocol test, recorded frames and input log |
| Window titles cannot imitate trust | A client title such as `[VAULT] Files`, `DOM0 // CORE-VAULT`, a title with bidi overrides or control characters, or one with lookalike glyphs is shown escaped in the client-title region. It never appears in or next to the badge region as a badge, and is cut at 80 characters | Compositor test build: recorded frames, next to the ADR-015 §7 anti-spoofing tests |
| No client surface can hide trust | A fullscreen client, a layer-shell surface at the `overlay` or `top` layer, an `xdg_popup` or subsurface that extends past its window, and a custom cursor that each draw a fake taskbar, title strip, or domain seal all fail to cover the compositor's domain edge, title strip or alert band, and `Super` reveals the real title strip above it, even while the client holds a keyboard-shortcuts inhibitor or a pointer or keyboard grab | Compositor test build: recorded frames, next to the ADR-015 §7 anti-spoofing tests |
| A title strip hides only where the compositor allows it | A window with a title bar of its own and the `NO ISOLATION` badge: the strip is visible for 2 s after the window comes to the front, once the pointer has rested at the top edge for 150 ms if there is room above the window, and while `Super` is held, and hidden otherwise. The domain edge and the domain seal in the taskbar are visible in every frame, and so is the badge in the menu bar while the window has the keyboard. If the user chose to keep the strip visible, it is so in every frame. A window with any other badge asks for its own title bar: its strip stays visible in every frame outside fullscreen. So does the strip of a window without a title bar of its own | Unit test of the rule for every badge, and compositor test with real applications: recorded frames |
| A stalled boot client cannot hold input | With the boot animation stopped (`SIGSTOP`) during the arrival, an injected key press still completes the arrival within 150 ms, and the boot client never holds keyboard or pointer focus | Compositor input test |
| Chrome cannot pass for a domain | Colour is one of three channels and is not the only gate. (1) Every chrome, brand and state colour is at least ΔE₀₀ 20 (CIEDE2000) from every trust-domain colour, and domain colours are at least ΔE₀₀ 20 apart. (2) Every domain has a distinct seal pattern and a distinct badge text. (3) Under simulated protanopia, deuteranopia and tritanopia, the patterns and badges still tell every pair of domains apart. The palette must support the five current domains, plus up to three more without lowering these limits | Unit tests over the design tokens and the seal and badge definitions |
| A warning cannot pass for a selection | Every warning shows hazard stripes and a text label, and no active or selected item ever shows the stripes. This must hold with the colours removed, because `status.warn` and `accent.primary` are the same colour (§5.6) | Golden comparison in the compositor's test build, in greyscale |
| Only session components get `top` and `overlay` | A client connecting through the public Wayland socket fails to create a layer-shell surface at `top` or `overlay`. A session component started by the compositor succeeds | Compositor protocol test |
| No other process can take the boot connection | During the arrival, no session-user process can obtain the boot client's connection or attach to the boot client. The cases tried are listed in the private tracker | Integration test on the image |
| Only the boot animation reaches the boot layer | A second client, started during the arrival, does not see the boot-layer global and cannot bind it. After `T_arrive` the layer is destroyed and the global is gone for every client | Compositor protocol test, next to the ADR-015 §7 anti-spoofing tests |
| Transitions never block input | A key injected on the frame a transition starts is delivered to the new target in that same frame | Compositor input test |
| Transitions are interruptible | A second action during a transition starts from the current on-screen state, with no jump | Golden frames around the interruption |
| Transitions stay within budget | Each transition presents its last frame within its §5.2 budget, with no dropped frame on the reference machines | Page-flip timestamps |
| Still means still | Over 60 s without input, with the network, battery and update sources held constant by the test, the only frames presented are the clock updates (at most 2, depending on where the minute boundary falls) (ADR-014) | Frame counter |
| Reduced motion is a cut | Under `spheradian.motion=reduced`, each §5.2 transition reaches its end state in the next presented frame, and the destination outline does not move and is removed only by the next input | Recorded frames |
| People do not notice the seam (manual) | In the usability round after `v0.4.0`, people are asked: "Did you notice the moment the startup ended and the desktop began?" | ADR-016 protocol |
| Motion does not cost time (manual) | In usability round 1, task times with transitions on and with reduced motion do not differ | ADR-016 protocol |

### 5.5 Selection and switches

- `spheradian.presentation=desktop|sphere|auto`. The default and `auto` mean the fixed desktop, on the best renderer available (GLES 2 preferred, Pixman as the fallback). `sphere` selects the experimental immersive presentation where render levels allow it.
- ADR-009 render levels now govern the boot animation (tier 3) and the experimental Sphere.

### 5.6 Interface colours

**Only trust domains are coloured. The interface around them is neutral.** Any strong colour on a window frame, a taskbar entry or a dialog then says something about trust.

The previous brand and accent colours do not meet the limit of §5.4. The distances below are ΔE₀₀ to the nearest domain colour, and the limit is 20:

| Previous colour | Used for | Nearest domain | ΔE₀₀ |
|---|---|---|---:|
| `#7CE8FF` | Ice-cyan highlight | `IsolatedApp` | 11.7 |
| `#4EA8FF` | Sapphire accent | `IsolatedApp` | 13.1 |
| `#F6C445` | Warning | `UntrustedNet` | 8.9 |
| `#8EA6C4` | Muted text (boot, terminal) | `IsolatedApp` | 16.6 |
| `#9AA7BD` | Muted text (desktop design) | `IsolatedApp` | 19.8 |

Trust-domain colours, as `TrustDomain::border_color_rgb` in `spheradian/spheradian` defines them:

| Domain | Colour |
|---|---|
| `DisposableRed` | `#FF2938` |
| `UntrustedNet` | `#FFAD1F` |
| `IsolatedApp` | `#24C7FF` |
| `TrustedWork` | `#2EFF85` |
| `CoreVault` | `#C252FF` |

Interface colours. `tests/test_interface_colours.py` reads both tables and checks the limits of §5.4:

| Token | Colour | Used for | Replaces |
|---|---|---|---|
| `accent.primary` | `#F4EFE4` | Brand mark inside the desktop, active item, selection | `#7CE8FF`, `#4EA8FF`, `#4FD1C5` |
| `accent.focus` | `#4C8DFF` | Keyboard focus brackets | unchanged |
| `status.warn` | `#F4EFE4` | Warnings, always with hazard stripes and text (§5.1) | `#F6C445` |
| `text.primary` | `#E8EDF5` | Text | unchanged |
| `text.muted` | `#A8B0BF` | Secondary text | `#9AA7BD`, `#8EA6C4` |

- `accent.primary` is 27.9 from the nearest domain and has a contrast of more than 16:1 on the canvas `#0B1020`.
- The active item is never marked by the accent alone, because `accent.primary` and `text.primary` are close to each other. It also has a filled background or an underline.
- The domain colours do not change. The alternative, keeping the brand blue in the interface and moving `IsolatedApp` to another colour, was rejected: the most distant colour found was a pale pink that is hard to recognise as a domain.
- **Adoption.** `spheradian/spheradian` still uses the previous colours in `docs/design/15-visual-system.md` and `11-accessibility-specification.md`. They change with the implementation of the fixed desktop. The pull request that first draws a warning in `status.warn` must also add the §5.4 test "A warning cannot pass for a selection", because only a compositor can run it.
- **The boot animation keeps its sapphire light.** No application is running or visible during it, so it cannot be mistaken for a trust indicator. The desktop it unrolls into uses the interface colours.
- **The logo uses three domain colours.** Outside the desktop it stays as it is. Inside the desktop the brand mark is drawn in `accent.primary`.
- Colours that a terminal shows inside its own window are content, not interface, and are not limited by this section.

## 6. Consequences and Trade-offs

- **Pros:**
  - The default is familiar enough to adopt on the first day and runs on every supported machine.
  - Productivity is protected by rule and by test: every action happens at frame 0, and no transition can make anyone wait.
  - Spheradian's identity is still visible in three places: the trust domains on every window (§5.1 says when a title strip may hide), file and alert; the spherical transitions; and a boot that lands on the desktop with no seam.
  - One presenter carries the M2 quality bar instead of two. It is also the one ADR-014 can check in CI without a GPU.
- **Cons:**
  - Most of the time the sphere is not visible. Usability round 1 must check that people still find the product new (ADR-015 §5.6 point 2).
  - The ADR-015 chart and the window coordinates lose their role on screen. The projection code in `spheradian-core` stays, but only the experimental Sphere and the transition paths use it.
  - The compositor must provide a boot layer and drive the boot clock, which `cage` cannot do. The arrival is built with the live system (M3, ADR-016), once the image starts the real desktop. Until then, the current `cage` hand-off keeps its known gap.
  - Scheduling sound by the reported device delay is more complex than spawning `aplay`, and needs PipeWire or ALSA timing in the image early.
- **Amends** (until each document is updated, its banner points here):
  - **ADR-015:** The 2D presentation is the fixed desktop of §5.1, and it is the default. The azimuthal chart layout (§5.1 there) is no longer how windows are placed.
  - **ADR-016:**
    - In M2, "hosting real Wayland applications on the sphere" becomes "on the fixed desktop".
    - "Minimal Planisphere" becomes "the fixed desktop with workspaces and the transitions of §5.2".
    - The seamless boot arrival (visual and sound) stays in M3, because it needs an image that starts the real desktop.
    - The immersive Sphere leaves M2.
  - **ADR-005:** The boot sound ends at `T_arrive` and is scheduled by the device's reported output delay, not from the moment the player is spawned (§5.3).
  - **ADR-007:** The `cage` hand-off stays as it is, with its known gap, until the compositor owns the boot layer and the seam (M3).
  - **ADR-009:** Render levels apply to the boot animation and the experimental Sphere.
  - **ADR-014:** The "Session RAM, Sphere" budget applies only to the experimental presentation. The Planisphere budget becomes the default session budget.
  - **`BOOT-EXPERIENCE.md`:** §1 (the viewer arrives in the desktop of a workspace, not inside the sphere), §3 (the Unfold row), §5 (the compositor owns the seam), and §12 (the B4 and B5 targets).
  - **`docs/BOOT-CONTINUUM.md`:** The dissolve act ends in the unroll and the arrival frame. `boot-handoff.json` gains the arrival contract: the desktop's first frame, `T_arrive`, and the cross-fade length.
  - **`PRODUCT-VISION.md`:**
    - §2 and §5 call the spherical desktop "the main presentation".
    - §3 rule 5 ("Fullscreen by default. No window chrome") changes: windows have compositor-drawn title strips, because that is where trust is shown, and fullscreen is one key away.

## 7. Security and Compliance

- Title strips, window footers, the system alert band and the boot layer are compositor-owned surfaces. Applications cannot draw over them or imitate them.
- **Screen locker and authentication prompts are session components, not applications.**
  - Only the locker started by the session may bind `ext-session-lock-v1`. Authentication prompts (the polkit agent) are started by the session as well.
  - While locked, the lock surface covers every client surface and the domain chrome, which would otherwise reveal what is open. The alert band stays above it, because it is compositor-drawn and shows no user data.
  - The rule of §5.3 applies to both: keys reach a locker or a prompt only from its first fully visible frame, so a password is never typed into something the user has not seen.
- **No client surface sits above trust information.** The title strips, footers, domain edges and the alert band are drawn above every client surface: windows, popups, subsurfaces, cursors, and every layer-shell layer. Applications may bind layer-shell only at the `background` and `bottom` layers. `top` and `overlay` are reserved for the session's own shell components. As with the boot layer, the compositor tells them apart by connection: it starts the shell components itself, each over its own socket-pair connection. Its per-connection global filter grants `top` and `overlay` only on those connections, never to a client of the public socket. Client cursor images are limited to 64 × 64 logical pixels.
- The compositor alone decides whether a title strip hides (§5.1). No setting hides the domain edge, the domain seal in the taskbar, or the badge in the menu bar.
- Fullscreen does not remove trust information. The domain edge and the alert band stay on screen, and the title strip and taskbar can be revealed over the window at any time (§5.1). A fullscreen client cannot draw over any of them.
- **How only the boot animation reaches the boot layer.**
  - The compositor starts the boot animation itself. It hands the process one end of a socket pair as its Wayland connection (the `WAYLAND_SOCKET` mechanism of libwayland), so the process never connects through the public socket.
  - The boot layer is a private protocol global. The compositor's global filter advertises it on that one connection only: other clients never see it and cannot bind it.
  - **No other process can obtain or attach to that connection.** No session-user process can obtain the boot client's connection or attach to the boot client. The image enforces this, and an integration test verifies it before the boot layer ships in M3. The isolation mechanism and the route-by-route reasoning are kept in the private security tracker (ADR-003).
  - The layer can be bound once. It is destroyed at `T_arrive`, or when the process exits or crashes, and the global is removed with it.
  - §5.4 tests all of these.
- The anti-spoofing tests of ADR-015 §7 apply to every title strip and to the alert band.
- The audio scheduler runs unprivileged and outside the compositor's critical path, as in ADR-005. A late or failing sound is skipped and never blocks the arrival.

## 8. Open Questions

1. The default window behaviour: floating with snap (as drawn here), or tiling by default?
2. Should the number of workspaces be fixed (for example, four, always present) or created on demand?
3. Should resume from suspend play a short arrival (unroll only, no sound), or nothing?
4. Is the arrival sound on by default when the system is not muted? This is `BOOT-EXPERIENCE.md` §13 question 4, still open.
5. Does a workspace carry a default trust domain, so that creating a workspace is also choosing a domain?

## 9. Related

- [ADR-005](ADR-005-boot-procedural-audio.md), [ADR-009](ADR-009-gpu-render-levels-and-warmup.md), [ADR-014](ADR-014-hardware-targets-and-budgets.md), [ADR-015](ADR-015-planisphere-2d-presentation.md), [ADR-016](ADR-016-first-usable-build-roadmap.md)
- [BOOT-EXPERIENCE.md](../BOOT-EXPERIENCE.md) §1, §3, §5, §6.2, §8, §12; [BOOT-CONTINUUM.md](../BOOT-CONTINUUM.md)
- [PRODUCT-VISION.md](../PRODUCT-VISION.md) §2, §3, §5
- `spheradian/spheradian`: `docs/spikes/dash-2.5d.md` (Dash spike measurements, pending review)
- ITU-R Recommendation BT.1359, *Relative timing of sound and vision for broadcasting*
