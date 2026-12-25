# ADR-020: One Container per Application, and a Badge That Shows Active Protection

**Date:** 2026-12-25  
**Status:** Accepted (2026-12-25, by the maintainer)  
**Author:** Senior Software Architect  
**Approver:** Fábio Mendes (`mendsec`)  
**Confidence:** Medium. The proof of concept of §7 has not been run yet.  
**Impact:** High  
**Reversibility:** Medium  

## 1. Executive Summary

- Every application runs in its own container, on an immutable system. The container uses the distribution that the application recommends or that the person chooses.
- The five trust domains become levels of protection. The compositor shows the level that was applied, never one that the application claims.
- Containers are OCI images that run without root, under rules that Spheradian writes and tests.

## 2. Context and Problem

- [PRODUCT-VISION.md](../PRODUCT-VISION.md) §4 made the trust domain the unit of isolation: a set of applications that share one sandbox. Two applications in the same domain could reach each other.
- The technology was open between bubblewrap and Flatpak.
- The maintainer defined the product on 2026-12-25. The badge shows the level of security that is active. The system is immutable, and each application is installed on its own, in a container with a distribution of its own.
- Other systems solve one half each:
  - **Qubes OS** isolates with virtual machines. The colour of a qube is a label chosen by the person, and [the system does not treat colours differently](https://doc.qubes-os.org/en/latest/introduction/getting-started.html).
  - **Distrobox** gives every application its distribution, but [isolation is not its aim](https://distrobox.it/), and a container can reach the whole home directory.

## 3. Scope

- **In scope:** the unit of isolation, the levels, who decides the badge, and in which release each part arrives.
- **Out of scope:** the image format and updates of the base system (ADR-013), the exact rules of each level, and the launcher's design. Threat models stay in the private tracker.

## 4. Options Considered

| Option | Distribution per application | Protects the rest of the system | Main cost |
|---|---|---|---|
| A. Distrobox | Yes | No | Does not keep the promise |
| B. Flatpak with our rules | No, it has its own runtimes | In part. It [depends on the permissions](https://secureblue.github.io/articles/flatpak) of each package | No choice of distribution |
| **C. OCI container with our rules (chosen)** | Yes | Yes, with a shared kernel | We write, test and maintain the rules and the images |
| D. One microVM per application | Yes | Strongest, each has its own kernel | Memory, graphics, and the need for KVM. Too heavy for the modest hardware of ADR-014 |

Flatpak may return later as one more source of applications, under the same rules.

## 5. Decision

### 5.1 The parts

- **Recipe.** A short, signed file for each application: recommended distribution, packages, and level. The person can change the distribution and the level.
- **Launcher.** A program in Rust (ADR-012) reads the recipe, creates the container, applies the protection, and starts the application in it.
- **Connection.** Every container gets its own Wayland connection, created by the launcher through `security-context-v1`. The compositor takes the level from that connection.
- **Data.** The application's image is read-only and is rebuilt on every update. The person's data lives apart from it.
- **Requests.** An application asks for a file, the camera or the screen. A dialog of the system asks the person, and only the chosen item is given.

### 5.2 The levels

| Badge | Network | Personal files | Also guaranteed |
|---|---|---|---|
| `DISP-RED // QUARANTINE` | Only if the person turns it on | None | Cannot see other applications. A new container every time, deleted on exit |
| `UNTRUSTED // NETWORK` | Yes, without the local network | Only what the person picks | Cannot see other applications |
| `ISOLATED // SANDBOX` | No | Only what the person picks | Cannot see other applications |
| `TRUSTED // VERIFIED` | Allowed destinations only | One work folder, which no other application gets unless the person picks it for both | Cannot see other applications. The image is signed, and checked before it starts |
| `DOM0 // CORE-VAULT` | No | Its own encrypted store | Cannot see other applications. Accepts no copy from other levels |
| `NO ISOLATION` | Not limited | Not limited | Nothing. For anything that runs outside a container |

### 5.3 The rules

1. The badge states what was applied. An application cannot choose or change it.
2. If a protection of the level cannot be applied, the application does not start.
3. Applications of the same level are isolated from each other too.
4. A change of level takes effect the next time the application starts.
5. An image that misses security updates is shown as out of date.

### 5.4 Releases

| Release | What arrives |
|---|---|
| `v0.1.0` | `NO ISOLATION` for everything that runs without a container |
| `v0.2.0` | The proof of concept of §7, and one Wayland connection per container |
| `v0.3.0` | The launcher, recipes for about six applications on two distributions, and the levels `UNTRUSTED`, `ISOLATED` and `DISP-RED` |
| `v0.4.0` | The live image carries applications as containers, not as system packages |
| `v0.5.0` | The levels `TRUSTED` and `CORE-VAULT`, any distribution, and updates of the images |
| After `v1.0.0` | `DISP-RED` in a microVM, from the same images, on hardware that can run it |

The dates do not change. If time runs short in `v0.3.0`, the list of applications gets shorter. The isolation tests stay.

## 6. Consequences and Trade-offs

- **Pros:**
  - The badge says something that a test can check.
  - An application cannot break the system or another application's libraries.
  - The same image can later run with a stronger boundary.
- **Cons:**
  - **The kernel is shared.** A flaw in it can cross a container. This is stronger than an unconfined container and weaker than Qubes OS, and public text must say so.
  - Every image needs security updates, and someone has to publish them.
  - Every additional distribution takes disk space. Recipes use few distributions by default.
  - Browsers have a sandbox of their own that can behave differently in a container. It must be tested for each one.
- The rule of ADR-016 stays: until the `v0.3.0` gate passes, no public text calls a trust domain a security boundary.

## 7. Validation

- **Proof of concept, one week, in `v0.2.0`.** Firefox on Fedora and `foot` on Debian, each in its container, both in the compositor.
  - It passes if neither can reach the files, the processes or the windows of the other.
  - It records disk space, memory and start-up time on an ADR-014 machine.
  - It checks that rootless containers still work when only the launcher may create user namespaces.
- **If it fails,** this ADR is reopened with the numbers.
- **`v0.3.0`:** every guarantee of §5.2 for the three levels has an automated test, including what is denied, and the gate of ADR-016 applies.

## 8. Follow-up Actions

1. `spheradian/spheradian`: add the `NO ISOLATION` badge.
2. Run the proof of concept.
3. ADR-013 compares the Debian base (ADR-018) with others again, because applications no longer depend on it. `bootc` still has [open problems on Debian](https://github.com/bootc-dev/bootc/issues/865).

## 9. Related

- [ADR-011](ADR-011-organization-and-product-structure.md), [ADR-012](ADR-012-implementation-language-policy.md), [ADR-014](ADR-014-hardware-targets-and-budgets.md), [ADR-016](ADR-016-first-usable-build-roadmap.md), [ADR-018](ADR-018-debian-sid-rolling-base.md), [ADR-019](ADR-019-fixed-desktop-spherical-transitions.md)
- Issue #13, `spheradian/spheradian#24`
