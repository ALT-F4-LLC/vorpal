mkdir -p "$ROOT" "$ISO/boot/grub" "$ISO/vorpal"
"$RSYNC/bin/rsync" -aW "$OS/" "$ROOT/"

permissions="$ROOT/usr/lib/vorpal-os/permissions"
if [ -f "$permissions" ]; then
    while read -r mode path; do
        [ -n "$mode" ] || continue
        case "$path" in
            /*|../*|*/../*|*/..)
                echo "invalid Vorpal OS permission path: $path" >&2
                exit 1
                ;;
        esac
        if [ ! -e "$ROOT/$path" ]; then
            echo "Vorpal OS permission target does not exist: $path" >&2
            exit 1
        fi
        chmod "$mode" "$ROOT/$path"
    done < "$permissions"
fi

mkdir -p "$ROOT/usr/local/sbin" "$ROOT/usr/lib/vorpal-install"
printf '%s\n' "$INSTALLER_SCRIPT" > "$ROOT/usr/local/sbin/vorpal-install"
chmod 0755 "$ROOT/usr/local/sbin/vorpal-install"
cp "$OS/boot/vmlinuz" "$ISO/boot/vmlinuz"
cp "$OS/boot/vmlinuz" "$ROOT/usr/lib/vorpal-install/vmlinuz"

mkdir -p "$INITRAMFS/bin" "$INITRAMFS/dev" "$INITRAMFS/proc" \
    "$INITRAMFS/sys" "$INITRAMFS/mnt/iso" "$INITRAMFS/mnt/squash" \
    "$INITRAMFS/mnt/rw" "$INITRAMFS/mnt/root"
cp "$BUSYBOX/bin/busybox" "$INITRAMFS/bin/busybox"
chmod +x "$INITRAMFS/bin/busybox"
cat > "$INITRAMFS/init" <<'EOF'
#!/bin/busybox sh
PATH=/bin
export PATH
/bin/busybox --install -s /bin

rescue() {
    echo "vorpal-iso: $1" > /dev/console
    exec sh </dev/console >/dev/console 2>&1
}

mount -t proc proc /proc 2>/dev/null || :
grep -qs ' /proc ' /proc/mounts || rescue "could not mount proc"
mount -t sysfs sysfs /sys 2>/dev/null || :
grep -qs ' /sys ' /proc/mounts || rescue "could not mount sysfs"
mount -t devtmpfs devtmpfs /dev 2>/dev/null || :
grep -qs ' /dev ' /proc/mounts || rescue "could not mount devtmpfs"

INIT_PATH=/sbin/init
ROOT_SPEC=
ROOTFSTYPE=ext4
RW_SIZE=75%
for cmdline_arg in $(cat /proc/cmdline); do
    case "$cmdline_arg" in
        root=*) ROOT_SPEC=${cmdline_arg#root=} ;;
        rootfstype=*) ROOTFSTYPE=${cmdline_arg#rootfstype=} ;;
        vorpal.rw_size=*) RW_SIZE=${cmdline_arg#vorpal.rw_size=} ;;
    esac
done
if [ -n "$ROOT_SPEC" ]; then
    root_device=
    attempt=0
    while [ "$attempt" -lt 30 ]; do
        root_device=$(findfs "$ROOT_SPEC" 2>/dev/null || :)
        [ -n "$root_device" ] && break
        attempt=$((attempt + 1))
        sleep 1
    done
    [ -n "$root_device" ] || rescue "could not find root device $ROOT_SPEC"
    mount -t "$ROOTFSTYPE" -o rw "$root_device" /mnt/root \
        || rescue "could not mount root device $ROOT_SPEC"
    mount --move /dev /mnt/root/dev \
        || rescue "could not move /dev into the new root"
    umount /proc || rescue "could not unmount proc"
    umount /sys || rescue "could not unmount sysfs"
    exec switch_root /mnt/root "$INIT_PATH"
    rescue "switch_root failed"
fi

found_iso=
attempt=0
while [ "$attempt" -lt 30 ]; do
    for device in /dev/sr* /dev/sd* /dev/vd* /dev/nvme*n*; do
        [ -b "$device" ] || continue
        if mount -t iso9660 -o ro "$device" /mnt/iso 2>/dev/null; then
            if [ -f /mnt/iso/vorpal/rootfs.squashfs ]; then
                found_iso=1
                break
            fi
            umount /mnt/iso
        fi
    done
    [ -n "$found_iso" ] && break
    attempt=$((attempt + 1))
    sleep 1
done
[ -n "$found_iso" ] || rescue "could not find the Vorpal ISO filesystem"

mount -t squashfs -o loop,ro /mnt/iso/vorpal/rootfs.squashfs /mnt/squash \
    || rescue "could not mount the SquashFS root"
mount -t tmpfs -o "size=$RW_SIZE" tmpfs /mnt/rw || rescue "could not mount the writable overlay"
mkdir -p /mnt/rw/upper /mnt/rw/work
mount -t overlay overlay -o lowerdir=/mnt/squash,upperdir=/mnt/rw/upper,workdir=/mnt/rw/work /mnt/root \
    || rescue "could not mount the overlay root"
mount --move /dev /mnt/root/dev || rescue "could not move /dev into the new root"
umount /proc
umount /sys
exec switch_root /mnt/root "$INIT_PATH"
rescue "switch_root failed"
EOF
chmod +x "$INITRAMFS/init"

pushd "$INITRAMFS"
find . | "$BUSYBOX/bin/busybox" cpio -o -H newc | gzip -9 > "$ISO/boot/initrd.img"
popd
@EARLY_MICROCODE@

cat > "$ISO/boot/grub/grub.cfg" <<'EOF'
set timeout=3
set default=0
menuentry "Vorpal Linux" {
    linux /boot/vmlinuz quiet console=tty0 console=@SERIAL@,115200
    initrd /boot/initrd.img
}
EOF

cat > "$PWD/grub-early.cfg" <<'EOF'
search --no-floppy --set=root --file /vorpal/rootfs.squashfs
set prefix=($root)/boot/grub
configfile ($root)/boot/grub/grub.cfg
EOF
GRUB_MODULES="all_video configfile echo fat iso9660 linux normal part_gpt part_msdos search search_fs_file test"

mkdir -p "$ISO/boot/grub/$EFI_PLATFORM"
cp "$GRUB/lib/grub/$EFI_PLATFORM"/*.mod "$GRUB/lib/grub/$EFI_PLATFORM"/*.lst \
    "$ISO/boot/grub/$EFI_PLATFORM/"
"$GRUB/bin/grub-mkimage" \
    -d "$GRUB/lib/grub/$EFI_PLATFORM" \
    -O "$EFI_PLATFORM" \
    -p /boot/grub \
    -c "$PWD/grub-early.cfg" \
    -o "$PWD/$EFI_BINARY" \
    $GRUB_MODULES

cp "$PWD/$EFI_BINARY" "$ROOT/usr/lib/vorpal-install/$EFI_BINARY"
cp "$ISO/boot/initrd.img" "$ROOT/usr/lib/vorpal-install/initrd.img"
cat > "$PWD/disk-early.cfg" <<'EOF'
search --no-floppy --set=root --file /EFI/vorpal/grub.cfg
set prefix=($root)/EFI/vorpal
configfile ($root)/EFI/vorpal/grub.cfg
EOF
"$GRUB/bin/grub-mkimage" \
    -d "$GRUB/lib/grub/$EFI_PLATFORM" \
    -O "$EFI_PLATFORM" \
    -p /EFI/vorpal \
    -c "$PWD/disk-early.cfg" \
    -o "$ROOT/usr/lib/vorpal-install/$EFI_BINARY" \
    $GRUB_MODULES

EFI_IMG="$PWD/efiboot.img"
rm -f "$EFI_IMG"
truncate -s 8M "$EFI_IMG"
export MTOOLS_SKIP_CHECK=1
"$MTOOLS/bin/mformat" -i "$EFI_IMG" -t 256 -h 2 -s 32 ::
"$MTOOLS/bin/mmd" -i "$EFI_IMG" ::/EFI ::/EFI/BOOT
"$MTOOLS/bin/mcopy" -i "$EFI_IMG" "$PWD/$EFI_BINARY" ::/EFI/BOOT/"$EFI_BINARY"

"$SQUASHFS_TOOLS/bin/mksquashfs" "$ROOT" "$ISO/vorpal/rootfs.squashfs" \
    -comp xz -noappend -all-root -no-xattrs

mkdir -p "$VORPAL_OUTPUT"
if [ "$BIOS_MODE" = "enabled" ]; then
    mkdir -p "$ISO/boot/grub/i386-pc"
    cp "$GRUB/lib/grub/i386-pc"/*.mod "$GRUB/lib/grub/i386-pc"/*.lst \
        "$ISO/boot/grub/i386-pc/"
    "$GRUB/bin/grub-mkimage" \
        -d "$GRUB/lib/grub/i386-pc" \
        -O i386-pc-eltorito \
        -p /boot/grub \
        -c "$PWD/grub-early.cfg" \
        -o "$ISO/boot/grub/bios.img" \
        biosdisk $GRUB_MODULES

    "$XORRISO/bin/xorriso" -as mkisofs \
        -iso-level 3 -full-iso9660-filenames -joliet -rational-rock \
        -volid VORPAL \
        --grub2-mbr "$GRUB/lib/grub/i386-pc/boot_hybrid.img" \
        -partition_offset 16 \
        --mbr-force-bootable \
        -append_partition 2 0xef "$EFI_IMG" \
        -appended_part_as_gpt \
        -c boot/boot.cat \
        -b boot/grub/bios.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info \
        -eltorito-alt-boot \
        -e --interval:appended_partition_2:all:: -no-emul-boot \
        -o "$VORPAL_OUTPUT/$NAME.iso" \
        "$ISO"
else
    "$XORRISO/bin/xorriso" -as mkisofs \
        -iso-level 3 -full-iso9660-filenames -joliet -rational-rock \
        -volid VORPAL \
        -append_partition 2 0xef "$EFI_IMG" \
        -appended_part_as_gpt \
        -c boot/boot.cat \
        -e --interval:appended_partition_2:all:: -no-emul-boot \
        -o "$VORPAL_OUTPUT/$NAME.iso" \
        "$ISO"
fi
echo "Created ISO image $VORPAL_OUTPUT/$NAME.iso"
