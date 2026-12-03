mkdir -p "$ROOT"

for artifact in $ARTIFACTS; do
    SOURCE_DIR="/$STORE_PREFIX/$artifact"
    TARGET_PATH="$STORE_PREFIX/$artifact"
    mkdir -p "$ROOT/$TARGET_PATH"
    echo "Copying artifact layer $artifact..."
    "$RSYNC/bin/rsync" -aW "$SOURCE_DIR/" "$ROOT/$TARGET_PATH"

    if [ -d "$SOURCE_DIR/bin" ]; then
        mkdir -p "$ROOT/usr/local/bin"
        for bin_file in "$SOURCE_DIR"/bin/*; do
            if [ -f "$bin_file" ]; then
                bin_name=$(basename "$bin_file")
                ln -sf "/$TARGET_PATH/bin/$bin_name" "$ROOT/usr/local/bin/$bin_name"
                echo "Symlinked $bin_name to /usr/local/bin"
            fi
        done
    fi
done

echo "Copying Vorpal operating system files..."
"$RSYNC/bin/rsync" -aW "$LINUX_VORPAL_SLIM/" "$ROOT"
echo "Copied Vorpal operating system files"

"$RSYNC/bin/rsync" -aWK "$SYSTEMD/" "$ROOT/"
"$RSYNC/bin/rsync" -aWK "$FIRMWARE/" "$ROOT/"
for overlay in $OVERLAYS; do
    "$RSYNC/bin/rsync" -aWK "$overlay/" "$ROOT/"
done

for artifact in $STORE_ARTIFACTS; do
    SOURCE_DIR="/$STORE_PREFIX/$artifact"
    TARGET_PATH="$STORE_PREFIX/$artifact"
    mkdir -p "$ROOT/$TARGET_PATH"
    echo "Copying Vorpal store artifact $artifact..."
    "$RSYNC/bin/rsync" -aW "$SOURCE_DIR/" "$ROOT/$TARGET_PATH"
done

mkdir -p "$ROOT/boot"
cp "$KERNEL/boot/vmlinuz" "$ROOT/boot/vmlinuz"
cp "$KERNEL/boot/System.map" "$ROOT/boot/System.map"
cp "$KERNEL/boot/config" "$ROOT/boot/config"
if [ -d "$KERNEL/lib/modules" ]; then
    mkdir -p "$ROOT/lib/modules"
    "$RSYNC/bin/rsync" -aW "$KERNEL/lib/modules/" "$ROOT/lib/modules/"
fi
for modules_path in "$ROOT/lib/modules/"*; do
    [ -d "$modules_path" ] || continue
    release=$(basename "$modules_path")
    LD_LIBRARY_PATH="$KMOD/lib" "$KMOD/sbin/depmod" -b "$ROOT" "$release"
    if ! depmod_output=$(LD_LIBRARY_PATH="$KMOD/lib" "$KMOD/sbin/depmod" \
        -e -F "$ROOT/boot/System.map" -b "$ROOT" "$release" 2>&1); then
        printf '%s\n' "$depmod_output" >&2
        echo "depmod symbol validation failed for $release" >&2
        exit 1
    fi
    if printf '%s\n' "$depmod_output" | grep -Fq 'needs unknown symbol'; then
        printf '%s\n' "$depmod_output" >&2
        echo "depmod found unknown symbols for $release" >&2
        exit 1
    fi
done

mkdir -p "$ROOT/dev" "$ROOT/proc" "$ROOT/sys" "$ROOT/run" \
    "$ROOT/tmp" "$ROOT/root" "$ROOT/mnt" "$ROOT/home"
chmod 1777 "$ROOT/tmp"

mkdir -p "$ROOT/etc/systemd/network" \
    "$ROOT/etc/systemd/system/getty@.service.d" \
    "$ROOT/etc/systemd/system/serial-getty@.service.d" \
    "$ROOT/etc/systemd/system" "$ROOT/etc/systemd/user" \
    "$ROOT/etc/pam.d" "$ROOT/etc/tmpfiles.d"
if ! grep -q '^vorpal:' "$ROOT/etc/passwd"; then
    printf 'vorpal:x:1000:1000:Vorpal User:/home/vorpal:/bin/bash\n' \
        >> "$ROOT/etc/passwd"
fi
if ! grep -q '^vorpal:' "$ROOT/etc/group"; then
    printf 'vorpal:x:1000:\n' >> "$ROOT/etc/group"
fi
if ! grep -q '^render:' "$ROOT/etc/group"; then
    printf 'render:x:105:\n' >> "$ROOT/etc/group"
fi
for group in video audio input render; do
    if grep -q "^$group:" "$ROOT/etc/group"; then
        awk -F: -v group="$group" '
            BEGIN { OFS = ":" }
            $1 == group && index("," $4 ",", ",vorpal,") == 0 {
                $4 = $4 == "" ? "vorpal" : $4 ",vorpal"
            }
            { print }
        ' "$ROOT/etc/group" > "$ROOT/etc/group.tmp"
        mv "$ROOT/etc/group.tmp" "$ROOT/etc/group"
    fi
done
if [ ! -e "$ROOT/etc/shadow" ]; then
    printf 'root::1::::::\nvorpal::1::::::\n' > "$ROOT/etc/shadow"
    chmod 0600 "$ROOT/etc/shadow"
fi
cat > "$ROOT/etc/tmpfiles.d/vorpal-home.conf" <<'EOF'
d /home/vorpal 0700 vorpal vorpal -
EOF
cat > "$ROOT/etc/pam.d/login" <<'EOF'
auth required pam_unix.so nullok
account required pam_unix.so
password required pam_unix.so nullok yescrypt
session required pam_loginuid.so
session optional pam_keyinit.so force revoke
session required pam_unix.so
session optional pam_umask.so silent
session optional pam_systemd.so
EOF
cat > "$ROOT/etc/pam.d/other" <<'EOF'
auth required pam_deny.so
account required pam_deny.so
password required pam_deny.so
session required pam_deny.so
EOF
for pam_file in su su-l; do
    cat > "$ROOT/etc/pam.d/$pam_file" <<'EOF'
auth sufficient pam_rootok.so
auth required pam_unix.so nullok
account required pam_unix.so
session required pam_unix.so
EOF
done
for pam_file in runuser runuser-l; do
    cat > "$ROOT/etc/pam.d/$pam_file" <<'EOF'
auth sufficient pam_rootok.so
session required pam_unix.so
EOF
done
ln -sfn /usr/lib/systemd/systemd "$ROOT/sbin/init"
cat > "$ROOT/etc/os-release" <<'EOF'
NAME="Vorpal Linux"
ID=vorpal
PRETTY_NAME="Vorpal Linux"
EOF
printf 'vorpal\n' > "$ROOT/etc/hostname"
: > "$ROOT/etc/machine-id"
cat > "$ROOT/etc/systemd/network/20-ethernet.network" <<'EOF'
[Match]
Type=ether
Kind=!*

[Network]
DHCP=yes
EOF
rm -f "$ROOT/etc/resolv.conf"
ln -s ../run/systemd/resolve/stub-resolv.conf "$ROOT/etc/resolv.conf"
test -x "$ROOT/usr/sbin/agetty"
cat > "$ROOT/etc/systemd/system/getty@.service.d/autologin.conf" <<'EOF'
[Service]
ExecStart=
ExecStart=-/usr/sbin/agetty --autologin vorpal --noclear %I $TERM
EOF
cat > "$ROOT/etc/systemd/system/serial-getty@.service.d/autologin.conf" <<'EOF'
[Service]
ExecCondition=/bin/sh -c 'exec stty -F /dev/%I >/dev/null 2>&1'
ExecStart=
ExecStart=-/usr/sbin/agetty -n -l /usr/local/sbin/vorpal-login --keep-baud 115200,57600,38400,9600 %I $TERM
EOF
cat > "$ROOT/etc/systemd/system/vorpal-booted.service" <<'EOF'
[Unit]
Description=Vorpal ISO boot marker
After=basic.target

[Service]
Type=oneshot
ExecStart=/bin/echo "vorpal-iso: booted"
StandardOutput=journal+console

[Install]
WantedBy=multi-user.target
EOF
cat > "$ROOT/etc/systemd/system/vorpal-autologin@.service" <<'EOF'
[Unit]
Description=Vorpal autologin session on %I
After=systemd-user-sessions.service systemd-logind.service getty-pre.target
Conflicts=getty@%i.service

[Service]
User=vorpal
PAMName=login
WorkingDirectory=~
TTYPath=/dev/%I
TTYReset=yes
TTYVHangup=yes
TTYVTDisallocate=yes
StandardInput=tty
StandardOutput=tty
StandardError=tty
Environment=TERM=linux
UtmpIdentifier=%I
UtmpMode=user
ExecStart=/bin/bash -l
Restart=always

[Install]
WantedBy=graphical.target multi-user.target
EOF
if [ -L "$ROOT/usr/local/bin/vorpal" ]; then
    cat > "$ROOT/etc/systemd/system/vorpal.service" <<'EOF'
[Unit]
Description=Vorpal Build System Services
After=network.target

[Service]
Type=simple
User=vorpal
StateDirectory=vorpal
Environment=PATH=/usr/local/bin:/usr/local/sbin:/usr/bin:/usr/sbin:/bin:/sbin
ExecStartPre=/usr/local/bin/vorpal system keys generate
ExecStart=/usr/local/bin/vorpal system services start --services agent,registry,worker
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
EOF
fi
if [ -d "$ROOT/bin" ] && [ ! -L "$ROOT/bin" ]; then
    ln -sfn /usr/bin/login "$ROOT/bin/login"
fi

set -- systemd-networkd.service systemd-resolved.service systemd-timesyncd.service \
    dbus-broker.service vorpal-booted.service vorpal-autologin@tty1.service \
    serial-getty@"$SERIAL".service
if [ -f "$ROOT/etc/systemd/system/vorpal.service" ]; then
    set -- "$@" vorpal.service
fi
if ! LD_LIBRARY_PATH="$SYSTEMD/usr/lib/systemd:$SYSTEMD/usr/lib" \
    "$SYSTEMD/usr/bin/systemctl" --root="$ROOT" enable "$@" \
    || ! LD_LIBRARY_PATH="$SYSTEMD/usr/lib/systemd:$SYSTEMD/usr/lib" \
    "$SYSTEMD/usr/bin/systemctl" --root="$ROOT" --global enable dbus-broker.service \
    || ! LD_LIBRARY_PATH="$SYSTEMD/usr/lib/systemd:$SYSTEMD/usr/lib" \
    "$SYSTEMD/usr/bin/systemctl" --root="$ROOT" set-default multi-user.target; then
    echo "systemctl --root failed; enabling systemd units manually" >&2
    wants="$ROOT/etc/systemd/system/multi-user.target.wants"
    mkdir -p "$wants"
    for unit in systemd-networkd.service systemd-resolved.service systemd-timesyncd.service; do
        ln -sfn "/usr/lib/systemd/system/$unit" "$wants/$unit"
    done
    ln -sfn /etc/systemd/system/vorpal-booted.service "$wants/vorpal-booted.service"
    ln -sfn /etc/systemd/system/vorpal-autologin@.service \
        "$wants/vorpal-autologin@tty1.service"
    ln -sfn /usr/lib/systemd/system/serial-getty@.service \
        "$wants/serial-getty@$SERIAL.service"
    if [ -f "$ROOT/etc/systemd/system/vorpal.service" ]; then
        ln -sfn /etc/systemd/system/vorpal.service "$wants/vorpal.service"
    fi
    ln -sfn /usr/lib/systemd/system/dbus-broker.service "$ROOT/etc/systemd/system/dbus.service"
    ln -sfn /usr/lib/systemd/user/dbus-broker.service "$ROOT/etc/systemd/user/dbus.service"
    ln -sfn /usr/lib/systemd/system/multi-user.target "$ROOT/etc/systemd/system/default.target"
fi
hwdb_library_path="$SYSTEMD/usr/lib/systemd:$SYSTEMD/usr/lib"
for overlay in $OVERLAYS; do
    hwdb_library_path="$hwdb_library_path:$overlay/usr/lib:$overlay/lib"
done
if ! LD_LIBRARY_PATH="$hwdb_library_path" \
    "$SYSTEMD/usr/bin/systemd-hwdb" --root="$ROOT" update; then
    echo "systemd-hwdb update failed" >&2
    exit 1
fi
if [ ! -f "$ROOT/etc/udev/hwdb.bin" ] && [ ! -f "$ROOT/usr/lib/udev/hwdb.bin" ]; then
    echo "systemd-hwdb did not create $ROOT/etc/udev/hwdb.bin or $ROOT/usr/lib/udev/hwdb.bin" >&2
    exit 1
fi

if [ -d "$ROOT/etc/ld.so.conf.d" ]; then
    if [ ! -f "$ROOT/etc/ld.so.conf" ] || ! grep -q 'ld.so.conf.d' "$ROOT/etc/ld.so.conf"; then
        printf 'include /etc/ld.so.conf.d/*.conf\n' >> "$ROOT/etc/ld.so.conf"
    fi
fi
if command -v ldconfig >/dev/null 2>&1; then
    ldconfig -r "$ROOT" || true
fi
CA_BUNDLE="$ROOT/etc/ssl/certs/ca-certificates.crt"
if [ -f "$CA_BUNDLE" ]; then
    ln -sfn certs/ca-certificates.crt "$ROOT/etc/ssl/cert.pem"
    awk -v dir="$ROOT/etc/ssl/certs" '
        /BEGIN CERTIFICATE/ { n++; file = sprintf("%s/vorpal-ca-%04d.pem", dir, n) }
        file { print > file }
        /END CERTIFICATE/ { close(file); file = "" }
    ' "$CA_BUNDLE"
    for cert in "$ROOT"/etc/ssl/certs/vorpal-ca-*.pem; do
        hash=$(openssl x509 -hash -noout -in "$cert")
        index=0
        while [ -e "$ROOT/etc/ssl/certs/$hash.$index" ]; do
            index=$((index + 1))
        done
        ln -s "$(basename "$cert")" "$ROOT/etc/ssl/certs/$hash.$index"
    done
fi
mkdir -p "$ROOT/usr/local/sbin"
cat > "$ROOT/usr/local/sbin/vorpal-login" <<'EOF'
#!/bin/bash
export HOME=/root
export PATH=/usr/local/bin:/usr/local/sbin:/usr/bin:/usr/sbin:/bin:/sbin
cd /root
exec /bin/bash -l
EOF
chmod +x "$ROOT/usr/local/sbin/vorpal-login"
cat >> "$ROOT/etc/profile" <<'EOF'
export PATH=/usr/local/bin:/usr/local/sbin:/usr/bin:/usr/sbin:/bin:/sbin
if [ -n "${HOME:-}" ]; then
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *) export PATH="$HOME/.local/bin:$PATH" ;;
    esac
fi
EOF
if [ -d "$ROOT/usr/lib/opengl-driver" ]; then
    cat >> "$ROOT/etc/profile" <<'EOF'
export LIBGL_DRIVERS_PATH=/run/opengl-driver/lib/dri
export GBM_BACKENDS_PATH=/run/opengl-driver/lib/gbm
EOF
fi

mkdir -p "$ROOT/usr/lib/vorpal-os"
permissions="$ROOT/usr/lib/vorpal-os/permissions"
: > "$permissions"
if [ -f "$ROOT/usr/bin/su" ]; then
    printf '4755 usr/bin/su\n' >> "$permissions"
fi
