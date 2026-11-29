#!/bin/sh
# Install, inspect, debug, uninstall, or restore the Spheradian Continuum boot
# theme and Plymouth-to-SpheradianDE handoff integration on a target root.
#
# Usage:
#   sudo scripts/install-boot-theme.sh install   [--root DIR] [--no-initramfs]
#   sudo scripts/install-boot-theme.sh uninstall [--root DIR] [--no-initramfs]
#   sudo scripts/install-boot-theme.sh restore   [--root DIR] [--no-initramfs]
#   scripts/install-boot-theme.sh status         [--root DIR]
#   sudo scripts/install-boot-theme.sh debug     [--duration SECS]
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
CHROOT_SRC="$REPO_ROOT/config/includes.chroot"

ACTION="${1:-}"
[ -n "$ACTION" ] || {
	echo "usage: $0 install|uninstall|restore|status|debug [--root DIR] [--no-initramfs] [--duration SECS]" >&2
	exit 2
}
shift

TARGET_ROOT="/"
REBUILD_INITRAMFS=1
DEBUG_DURATION=7

while [ "$#" -gt 0 ]; do
	case "$1" in
	--root)
		shift
		TARGET_ROOT="${1:?--root requires a path}"
		case "$TARGET_ROOT" in
		/*) ;;
		*)
			echo "error: --root must be an absolute path, got '$TARGET_ROOT'" >&2
			exit 2
			;;
		esac
		;;
	--no-initramfs)
		REBUILD_INITRAMFS=0
		;;
	--duration)
		shift
		DEBUG_DURATION="${1:?--duration requires seconds}"
		case "$DEBUG_DURATION" in
		'' | *[!0-9.]* | *.*.* | .)
			echo "error: --duration must be a positive number, got '$DEBUG_DURATION'" >&2
			exit 2
			;;
		esac
		;;
	*)
		echo "unknown option: $1" >&2
		exit 2
		;;
	esac
	shift
done

TARGET_ROOT="${TARGET_ROOT%/}"
BACKUP_DIR="${TARGET_ROOT}/var/lib/spheradianos/boot-theme-backup"

require_root_if_host() {
	if [ -z "$TARGET_ROOT" ] && [ "$(id -u)" -ne 0 ]; then
		echo "error: installing to / requires root (run with sudo)" >&2
		exit 1
	fi
}

rebuild_initramfs_if_needed() {
	[ "$REBUILD_INITRAMFS" -eq 1 ] || return 0
	[ -z "$TARGET_ROOT" ] || return 0
	if command -v update-initramfs >/dev/null 2>&1; then
		update-initramfs -u
	elif command -v dracut >/dev/null 2>&1; then
		dracut --regenerate-all --force
	else
		echo "warning: neither update-initramfs nor dracut found; rebuild initramfs manually" >&2
	fi
}

backup_file() {
	rel="$1"
	dst="${TARGET_ROOT}${rel}"
	bkp="${BACKUP_DIR}${rel}"
	mkdir -p "$(dirname "$bkp")"
	if [ -e "$dst" ] && [ ! -e "$bkp" ] && [ ! -e "${bkp}.absent" ]; then
		cp -a "$dst" "$bkp"
	elif [ ! -e "$dst" ] && [ ! -e "$bkp" ] && [ ! -e "${bkp}.absent" ]; then
		: >"${bkp}.absent"
	fi
}

restore_file() {
	rel="$1"
	dst="${TARGET_ROOT}${rel}"
	bkp="${BACKUP_DIR}${rel}"
	if [ -e "$bkp" ]; then
		mkdir -p "$(dirname "$dst")"
		cp -a "$bkp" "$dst"
	elif [ -e "${bkp}.absent" ]; then
		rm -rf "$dst"
	fi
}

do_install() {
	require_root_if_host
	mkdir -p "$BACKUP_DIR"

	for rel in \
		/usr/share/plymouth/themes/spheradian \
		/usr/share/plymouth/themes/spheradian-still \
		/etc/plymouth/plymouthd.conf \
		/etc/initramfs-tools/hooks/spheradianos-splash-themes \
		/etc/initramfs-tools/scripts/init-top/spheradianos-motion \
		/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf \
		/etc/systemd/system/spheradian-session.service \
		/etc/systemd/system/spheradian-plymouth-failsafe.service \
		/usr/share/spheradianos/boot-handoff.json \
		/usr/lib/spheradianos/plymouth-handoff \
		/usr/lib/spheradianos/spheradian-handoff-launch \
		/usr/lib/spheradianos/spheradian-session \
		/usr/lib/spheradianos/spheradian-boot-3d \
		/usr/lib/spheradianos/spheradian-continuum-bridge; do
		backup_file "$rel"
	done

	# 1. Install Plymouth themes (animated + reduced-motion static fallback)
	mkdir -p "${TARGET_ROOT}/usr/share/plymouth/themes"
	rm -rf "${TARGET_ROOT}/usr/share/plymouth/themes/spheradian" \
		"${TARGET_ROOT}/usr/share/plymouth/themes/spheradian-still"
	cp -a "${CHROOT_SRC}/usr/share/plymouth/themes/spheradian" \
		"${TARGET_ROOT}/usr/share/plymouth/themes/"
	cp -a "${CHROOT_SRC}/usr/share/plymouth/themes/spheradian-still" \
		"${TARGET_ROOT}/usr/share/plymouth/themes/"

	# 2. Set default theme in plymouthd.conf
	install -D -m 0644 "${CHROOT_SRC}/etc/plymouth/plymouthd.conf" \
		"${TARGET_ROOT}/etc/plymouth/plymouthd.conf"

	# 3. Install initramfs hooks (reduced-motion selector + theme copier)
	install -D -m 0755 "${CHROOT_SRC}/etc/initramfs-tools/hooks/spheradianos-splash-themes" \
		"${TARGET_ROOT}/etc/initramfs-tools/hooks/spheradianos-splash-themes"
	install -D -m 0755 "${CHROOT_SRC}/etc/initramfs-tools/scripts/init-top/spheradianos-motion" \
		"${TARGET_ROOT}/etc/initramfs-tools/scripts/init-top/spheradianos-motion"

	# 4. Install shared visual continuity contract and flicker-free handoff helpers
	install -D -m 0644 "${CHROOT_SRC}/usr/share/spheradianos/boot-handoff.json" \
		"${TARGET_ROOT}/usr/share/spheradianos/boot-handoff.json"
	install -D -m 0644 "${CHROOT_SRC}/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf" \
		"${TARGET_ROOT}/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf"
	install -D -m 0644 "${CHROOT_SRC}/etc/systemd/system/spheradian-session.service" \
		"${TARGET_ROOT}/etc/systemd/system/spheradian-session.service"
	install -D -m 0644 "${CHROOT_SRC}/etc/systemd/system/spheradian-plymouth-failsafe.service" \
		"${TARGET_ROOT}/etc/systemd/system/spheradian-plymouth-failsafe.service"
	install -D -m 0755 "${CHROOT_SRC}/usr/lib/spheradianos/plymouth-handoff" \
		"${TARGET_ROOT}/usr/lib/spheradianos/plymouth-handoff"
	install -D -m 0755 "${CHROOT_SRC}/usr/lib/spheradianos/spheradian-handoff-launch" \
		"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-handoff-launch"
	install -D -m 0755 "${CHROOT_SRC}/usr/lib/spheradianos/spheradian-session" \
		"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-session"
	boot3d_src=""
	if [ -x "${CHROOT_SRC}/usr/lib/spheradianos/spheradian-boot-3d" ]; then
		boot3d_src="${CHROOT_SRC}/usr/lib/spheradianos/spheradian-boot-3d"
	elif [ -x "${REPO_ROOT}/src/boot-3d/target/release/spheradian-boot-3d" ]; then
		boot3d_src="${REPO_ROOT}/src/boot-3d/target/release/spheradian-boot-3d"
	fi
	if [ -n "$boot3d_src" ]; then
		install -D -m 0755 "$boot3d_src" \
			"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-boot-3d"
	fi
	bridge_src=""
	if [ -x "${CHROOT_SRC}/usr/lib/spheradianos/spheradian-continuum-bridge" ]; then
		bridge_src="${CHROOT_SRC}/usr/lib/spheradianos/spheradian-continuum-bridge"
	elif [ -x "${REPO_ROOT}/src/continuum-bridge/target/release/spheradian-continuum-bridge" ]; then
		bridge_src="${REPO_ROOT}/src/continuum-bridge/target/release/spheradian-continuum-bridge"
	fi
	if [ -n "$bridge_src" ]; then
		install -D -m 0755 "$bridge_src" \
			"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-continuum-bridge"
	fi

	if [ -z "$TARGET_ROOT" ] && command -v plymouth-set-default-theme >/dev/null 2>&1; then
		plymouth-set-default-theme spheradian || true
	fi
	if [ -z "$TARGET_ROOT" ] && command -v systemctl >/dev/null 2>&1; then
		systemctl daemon-reload 2>/dev/null || true
	fi
	rebuild_initramfs_if_needed
	echo "Installed Spheradian Continuum boot theme and handoff into ${TARGET_ROOT:-/}."
}

do_restore() {
	require_root_if_host
	if [ -d "$BACKUP_DIR" ]; then
		rm -rf "${TARGET_ROOT}/usr/share/plymouth/themes/spheradian" \
			"${TARGET_ROOT}/usr/share/plymouth/themes/spheradian-still"
		for rel in \
			/usr/share/plymouth/themes/spheradian \
			/usr/share/plymouth/themes/spheradian-still \
			/etc/plymouth/plymouthd.conf \
			/etc/initramfs-tools/hooks/spheradianos-splash-themes \
			/etc/initramfs-tools/scripts/init-top/spheradianos-motion \
			/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf \
			/etc/systemd/system/spheradian-session.service \
			/etc/systemd/system/spheradian-plymouth-failsafe.service \
			/usr/share/spheradianos/boot-handoff.json \
			/usr/lib/spheradianos/plymouth-handoff \
			/usr/lib/spheradianos/spheradian-handoff-launch \
			/usr/lib/spheradianos/spheradian-session \
			/usr/lib/spheradianos/spheradian-boot-3d \
			/usr/lib/spheradianos/spheradian-continuum-bridge; do
			restore_file "$rel"
		done
		rm -rf "$BACKUP_DIR"
	else
		rm -f "${TARGET_ROOT}/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf" \
			"${TARGET_ROOT}/usr/share/spheradianos/boot-handoff.json" \
			"${TARGET_ROOT}/usr/lib/spheradianos/plymouth-handoff" \
			"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-handoff-launch" \
			"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-boot-3d" \
			"${TARGET_ROOT}/usr/lib/spheradianos/spheradian-continuum-bridge"
		if [ -f "${TARGET_ROOT}/etc/plymouth/plymouthd.conf" ]; then
			printf '[Daemon]\nTheme=details\n' >"${TARGET_ROOT}/etc/plymouth/plymouthd.conf"
		fi
	fi

	if [ -z "$TARGET_ROOT" ] && command -v systemctl >/dev/null 2>&1; then
		systemctl daemon-reload 2>/dev/null || true
	fi
	rebuild_initramfs_if_needed
	echo "Removed Spheradian Continuum boot theme and restored previous state in ${TARGET_ROOT:-/}."
}

do_status() {
	echo "Target root: ${TARGET_ROOT:-/}"
	if [ -f "${TARGET_ROOT}/etc/plymouth/plymouthd.conf" ]; then
		echo "--- plymouthd.conf ---"
		cat "${TARGET_ROOT}/etc/plymouth/plymouthd.conf"
	else
		echo "plymouthd.conf: absent"
	fi
	for p in \
		/usr/share/plymouth/themes/spheradian/spheradian.plymouth \
		/usr/share/plymouth/themes/spheradian-still/spheradian-still.plymouth \
		/usr/share/spheradianos/boot-handoff.json \
		/etc/systemd/system/plymouth-quit.service.d/spheradian-handoff.conf \
		/usr/lib/spheradianos/plymouth-handoff \
		/usr/lib/spheradianos/spheradian-boot-3d \
		/usr/lib/spheradianos/spheradian-continuum-bridge; do
		if [ -e "${TARGET_ROOT}${p}" ]; then
			printf '  [OK] %s\n' "$p"
		else
			printf '  [MISSING] %s\n' "$p"
		fi
	done
	if [ -d "$BACKUP_DIR" ]; then
		echo "Rollback backup: present ($BACKUP_DIR)"
	else
		echo "Rollback backup: none"
	fi
}

do_debug() {
	require_root_if_host
	command -v plymouthd >/dev/null 2>&1 || {
		echo "error: plymouthd not found" >&2
		exit 1
	}
	debug_log=$(mktemp /tmp/plymouth-spheradian-debug.XXXXXX.log)
	trap 'plymouth quit 2>/dev/null || true' EXIT INT TERM
	echo "Starting Plymouth in debug mode for ${DEBUG_DURATION}s (press Esc for verbose details)..."
	plymouthd --debug --debug-file="$debug_log" --mode=boot
	plymouth --show-splash
	for unit in \
		systemd-journald.service \
		systemd-udevd.service \
		systemd-tmpfiles-setup.service \
		dbus.service \
		systemd-logind.service \
		systemd-user-sessions.service; do
		sleep 0.7
		plymouth update --status="$unit" || true
	done
	sleep "$DEBUG_DURATION"
	plymouth update --status=spheradian-ready || true
	sleep 0.4
	plymouth quit || true
	echo "Debug log written to $debug_log"
}

case "$ACTION" in
install) do_install ;;
uninstall | restore) do_restore ;;
status) do_status ;;
debug) do_debug ;;
*)
	echo "unknown action: $ACTION" >&2
	exit 2
	;;
esac
