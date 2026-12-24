# Spheradian Boot Continuum — Animação Única 3D (`wgpu`, Atmosfera B) → `brush` Real

> **Princípio central:** uma única sequência 3D em tempo real com áudio travado no Frame 0 — sem duas animações separadas, sem HUD ou desktop simulado, sem demo Matrix — entregando diretamente no shell **`brush`** real dentro do **`foot`** na mesma paleta obsidiana `#050810`.

> **Amended:** [ADR-019](adr/ADR-019-fixed-desktop-spherical-transitions.md) replaces the final dissolve: the dome unrolls into the real desktop, the last boot frame is the first desktop frame, and the sound ends on that frame. `boot-handoff.json` gains the arrival contract.

## Arquitetura Unificada (Caminho A / Atmosfera B)

| Camada | Componente | Papel |
|---|---|---|
| **Cortina silenciosa (`initramfs`)** | Plymouth (`spheradian` / `spheradian-still`, `96.3 KiB`) | Cobre o texto do SeaBIOS/kernel com obsidiana pura `#050810` sem reproduzir uma segunda animação 2D antes do 3D (`spheradian-still` preserva o modo acessível `spheradian.motion=reduced`). |
| **Ponte `< 2 ms`** | `spheradian-continuum-bridge --orb` (`wl_shm`, `316 KiB`) | Mantém `#050810` enquanto o `wgpu` inicializa Vulkan/Lavapipe no compositor único `cage`, saindo assim que o 3D assume foco. |
| **Animação 3D única + Áudio travado no Frame 0** | `spheradian-boot-3d` (`src/boot-3d/`, Rust `#![forbid(unsafe_code)]` + `wgpu 30.0` + WGSL + `audio.rs`) | No **exato Frame 0** (após inicialização do `wgpu`), zera o relógio (`t = 0.000 s`), oculta o cursor e dispara a síntese estéreo PCM via `aplay -B 25000` (`first_audible_s = 0.000 s`, `duration = 5.19 s`, cap `-12 dBFS`):<br>• **`0.00–0.85 s`:** ignição do orbe safira 3D a partir do `#050810` + sino cristalino e sub-grave.<br>• **`0.85–2.15 s`:** ondas *fluid-glass* orgânicas em tempo real + anéis orbitais 3D ocluídos (sem nome escrito: a esfera é a identidade).<br>• **`2.15–2.75 s`:** amortecimento para vidro óptico e travamento dos anéis.<br>• **`2.75–3.95 s`:** câmera sem *roll* (`z = 5.20 → 0.00`) atravessa a membrana safira sincronizada ao *whoosh riser* e revela o domo geodésico 3D puro.<br>• **`3.95–4.55 s`:** dissolve suave para `#050810` junto ao acorde de chegada. |
| **Sessão real (zero simulação)** | `/usr/bin/foot` + `/usr/bin/brush --login` (`/etc/xdg/foot/foot.ini` `[colors-dark]` `background=050810`, `foreground=ebf3fa`, `cursor=050810 7ce8ff`) | O prompt real do `brush` surge diretamente sobre o mesmo `#050810`, pronto para uso imediato. (O protótipo legado `/usr/bin/spheradian` só é acessível via `spheradian.demo=1`.) |

## Contrato visual compartilhado (`boot-handoff.json` v2.0)

Quando o SpheradianDE real estiver pronto no repositório `spheradian`, basta ler [boot-handoff.json](file:///run/user/1000/doc/7d74ee1e/spheradianos/.claude/worktrees/boot-continuum/config/includes.chroot/usr/share/spheradianos/boot-handoff.json) (`#050810` linear `(0.001518, 0.002428, 0.005182)`, `dome_radius = 14.0`, `interior_fov_deg = 62.0`, `interior_camera_pos = [0, 0, 0]`) para herdar diretamente o interior 3D sem nenhum corte.

## Comandos úteis

```bash
# Compilar e testar o motor 3D + áudio sincronizado
scripts/build-boot-3d.sh

# Pré-visualizar a animação 3D + áudio na GPU nativa do host (Space=repetir, R=reduced, Esc=sair)
config/includes.chroot/usr/lib/spheradianos/spheradian-boot-3d --hold

# Rodar todos os testes unitários e validação real em KVM QEMU
PYTHONPATH=tests:. python3 -m unittest test_boot_timeline test_boot_splash test_boot_handoff test_boot_watch test_boot_audio test_distro_config -v
python3 scripts/boot-test.py spheradianos-continuum-amd64.hybrid.iso
```
