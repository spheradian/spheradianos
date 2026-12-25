# SpheradianOS

**The Linux system that will start in the [Spheradian](https://github.com/spheradian/spheradian) desktop.**

**[Website](https://spheradian.github.io/)** · **[Development progress](https://spheradian.github.io/progress/)**

SpheradianOS is based on Debian. The aim is a system that applications cannot break: each one in its own container, on an immutable base with signed updates. It should also run well on modest hardware. This repository has the recipe of the image, the boot experience and the tests that boot it.

> **In early development.** Today the image starts in a virtual machine and ends in a terminal, not in the desktop. There is no installer and no release, and applications are not isolated from each other.

---

## Current Status

| Works today | Does not work yet |
|---|---|
| A live image for `amd64`, built from Debian `sid`, for BIOS and UEFI | Starting in the Spheradian desktop |
| An animated start, or a still image with reduced motion | Installing it, and updating it safely |
| A graphical session with the `foot` terminal and the `brush` shell | One container per application |
| Plain-text reports when a service fails or the start stalls | A browser, Wi-Fi setup and firmware for real computers |
| Automated boot tests in QEMU, in CI and every day | Tests on real computers |

An old version of the desktop is in the image as a demo. It opens with `spheradian.demo=1` on the kernel command line.

Until milestone **M5** is complete, the trust domains of Spheradian are **not** a security boundary.

---

## Roadmap

Each release comes out only when it passes its gate. [ADR-016](docs/adr/ADR-016-first-usable-build-roadmap.md) has the gates, and the [progress page](https://spheradian.github.io/progress/) the state of each item. The first three releases are of the desktop, and run on an existing Linux system.

| Release | Milestone | What it brings |
|---|---|---|
| `v0.1` | **M2** | Real applications in the desktop, in a window |
| `v0.2` | **M2** | A desktop session for daily use |
| `v0.3` | **M5** | One container per application ([ADR-020](docs/adr/ADR-020-one-container-per-application.md)) |
| `v0.4` | **M3** | **SpheradianOS without installing:** an image that starts in that desktop, with browser, Wi-Fi, audio and firmware |
| `v0.5` | **M4** | **SpheradianOS installed:** installer, immutable base, signed updates and rollback |
| `v1.0` | **M6** | A stable system, also for Raspberry Pi 4 and 5 |

Milestone numbers are names, not an order. **M0** (base image) and **M1** (prototype session) came before. The steps of the boot experience, `B0` to `B7`, are in [BOOT-EXPERIENCE.md](docs/BOOT-EXPERIENCE.md).

---

## What Is Original Here

The kernel, drivers, systemd, Mesa and the other packages come unchanged from Debian. The project's own work is built on top:

- **The desktop**, a Wayland compositor in safe Rust, in [its own repository](https://github.com/spheradian/spheradian).
- **The boot experience**, driven by what `systemd` really does, with a watchdog.
- **Planned:** the application launcher and its isolation, the immutable base, the installer and the first start.

Code that runs on the user's machine is written in Rust, apart from small shell and `systemd` glue. Shell and Python build and test the image ([ADR-012](docs/adr/ADR-012-implementation-language-policy.md)).

---

## Building & Running the Image

First build the programs that go into the image. This needs `git` and `podman`:

```sh
scripts/build-spheradian.sh        # the demo of the desktop
scripts/build-brush.sh             # the shell
scripts/build-audio-synth.sh       # the boot sound
scripts/build-boot-3d.sh           # the animated start
scripts/build-continuum-bridge.sh  # from the animation to the session
```

Then build the image in a Debian container, which works on any host with `podman`:

```sh
sudo scripts/build-in-container.sh   # produces live-image-amd64.hybrid.iso
```

On a Debian host, you can also build it directly:

```sh
sudo apt install live-build debootstrap squashfs-tools xorriso python3
sudo scripts/build.sh
```

Start it in QEMU (`sudo apt install qemu-system-x86 ovmf`):

```sh
scripts/run-qemu.sh          # BIOS
scripts/run-qemu.sh --uefi   # UEFI, needs OVMF
scripts/size-report.sh       # size of the image and number of packages
```

### Kernel Command-Line Switches

- `spheradian.motion=reduced`: a still image instead of the animation.
- `spheradian.session=console`: a text console instead of the graphical session.
- `spheradian.demo=1`: the old demo of the desktop.
- `plymouth.enable=0`, or removing `splash`: start in plain text.
- `Esc` during the start: show the detailed text output.

---

## Testing & Boot Splash Verification

### Static & Security Checks (no root required)

```sh
python3 -m unittest discover -s tests -v   # config, systemd unit, timeline math, and splash checks
ruff check scripts tests                   # Python linting, import sorting, and Bandit security rules
ruff format --check scripts tests          # Python formatting check
shellcheck auto/config auto/build auto/clean scripts/*.sh \
  config/hooks/live/9000-spheradianos-trim.hook.chroot \
  config/includes.chroot/usr/lib/spheradianos/boot-watch \
  config/includes.chroot/etc/initramfs-tools/hooks/* \
  config/includes.chroot/etc/initramfs-tools/scripts/init-top/* \
  config/includes.chroot/etc/profile.d/*.sh
shfmt -d auto/config auto/build auto/clean scripts/*.sh \
  config/hooks/live/9000-spheradianos-trim.hook.chroot \
  config/includes.chroot/usr/lib/spheradianos/boot-watch \
  config/includes.chroot/etc/initramfs-tools/hooks/* \
  config/includes.chroot/etc/initramfs-tools/scripts/init-top/* \
  config/includes.chroot/etc/profile.d/*.sh
pre-commit run --all-files                 # local mirror via .pre-commit-config.yaml
```

### Boot Splash & Headless QEMU Tests

```sh
scripts/gen-boot-assets.py                 # regenerate the Plymouth theme (images and scripts)
scripts/boot-test.py                       # boot the ISO headless in QEMU and verify the splash contract
scripts/boot-test.py --reduced-motion      # verify the still-frame variant (spheradian.motion=reduced)
scripts/boot-test.py --fault fail          # inject a failed systemd unit: expects a plain-text report
scripts/boot-test.py --fault stall         # inject a stalled boot: expects the 20 s watchdog report
scripts/boot-test.py --console             # test the text console instead of the graphical session
scripts/boot-test.py --uefi                # any of the above under UEFI (OVMF and GRUB), ISO attached as a disk
```

---

## Repository Layout

- [`auto/`](auto/) and [`config/`](config/): the `live-build` recipe. [`auto/config`](auto/config) has the options of the image, and `config/package-lists/` a reason for every package.
- [`src/`](src/): the Rust programs of the boot experience.
- [`scripts/`](scripts/): build, QEMU, boot tests and boot assets.
- [`tests/`](tests/): unit and configuration tests.
- [`docs/`](docs/): design, decisions and references.

## Documentation

- [Decision records (ADRs)](docs/adr/README.md): the large decisions of the whole project, with reasons and costs.
- [Product vision](docs/PRODUCT-VISION.md) and [organization map](docs/ORGANIZATION.md). Where they differ from the ADRs, the ADRs are right.
- [Distribution design](docs/DISTRO-DESIGN.md), [architecture](docs/ARCHITECTURE.md) and [boot experience](docs/BOOT-EXPERIENCE.md).
- [Engineering plan](docs/ENGINEERING-PLAN.md) and [references](docs/REFERENCES.md).

## Contributing

Small fixes can go straight to a pull request. [CONTRIBUTING.md](CONTRIBUTING.md) explains the rest. Please report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes.

---

## License

[Apache License 2.0](LICENSE). The names and logos of Spheradian and SpheradianOS are not covered by the code licence.
