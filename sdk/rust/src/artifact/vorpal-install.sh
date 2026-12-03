#!/usr/bin/env bash
set -euo pipefail

INSTALL_USER=vorpal
INSTALL_HOSTNAME=vorpal
SWAP_SIZE=8G
SWAP_SIZE_SET=0
PASSWORD_FILE=
ASSUME_YES=0
ROOT_MODE_REQUESTED=0
ROOT_DIR=

usage() {
    cat <<'EOF'
Usage: vorpal-install [--user NAME] [--hostname NAME] [--password-file FILE] [--yes] (--root DIR | [--swap SIZE] DISK)
EOF
}

fail() {
    printf 'vorpal-install: %s\n' "$*" >&2
    exit 1
}

while (($#)); do
    case "$1" in
        --user)
            (($# >= 2)) || fail "--user requires a value"
            INSTALL_USER=$2
            shift 2
            ;;
        --hostname)
            (($# >= 2)) || fail "--hostname requires a value"
            INSTALL_HOSTNAME=$2
            shift 2
            ;;
        --root)
            (($# >= 2)) || fail "--root requires a value"
            [[ $ROOT_MODE_REQUESTED -eq 0 ]] || fail "--root may only be specified once"
            ROOT_MODE_REQUESTED=1
            ROOT_DIR=$2
            shift 2
            ;;
        --swap)
            (($# >= 2)) || fail "--swap requires a value"
            SWAP_SIZE=$2
            SWAP_SIZE_SET=1
            shift 2
            ;;
        --password-file)
            (($# >= 2)) || fail "--password-file requires a value"
            PASSWORD_FILE=$2
            shift 2
            ;;
        --yes)
            ASSUME_YES=1
            shift
            ;;
        --help|-h)
            usage
            exit 0
            ;;
        --)
            shift
            break
            ;;
        -*)
            fail "unknown option: $1"
            ;;
        *)
            break
            ;;
    esac
done

if [[ $ROOT_MODE_REQUESTED -eq 1 ]]; then
    [[ $# -eq 0 ]] || fail "--root cannot be combined with a disk argument"
    [[ $SWAP_SIZE_SET -eq 0 ]] || fail "--swap is only valid with DISK"
    INSTALL_MODE=root
    TARGET=$ROOT_DIR
else
    [[ $# -eq 1 ]] || {
        usage >&2
        exit 2
    }
    INSTALL_MODE=disk
    DISK=$1
    TARGET=/mnt/vorpal-target
fi
while [[ $INSTALL_MODE == root && $ROOT_DIR == */ && $ROOT_DIR != / ]]; do
    ROOT_DIR=${ROOT_DIR%/}
    TARGET=$ROOT_DIR
done

[[ $EUID -eq 0 ]] || fail "must be run as root"
[[ -d /sys/firmware/efi ]] || fail "boot the live system in UEFI mode before installing"
[[ $INSTALL_USER =~ ^[a-z_][a-z0-9_-]*$ ]] || fail "invalid username: $INSTALL_USER"
[[ $INSTALL_HOSTNAME =~ ^[a-zA-Z0-9-]+$ ]] || fail "invalid hostname: $INSTALL_HOSTNAME"

resolve_parent_device() {
    local device=$1 parent_name
    device=$(readlink -f "$device")
    while [[ -b $device ]]; do
        parent_name=$(lsblk -no PKNAME "$device" 2>/dev/null | head -n 1 | tr -d '[:space:]' || true)
        [[ -n $parent_name ]] || break
        device=$(readlink -f "/dev/$parent_name")
    done
    printf '%s\n' "$device"
}

LIVE_ISO=$(blkid -L VORPAL 2>/dev/null || true)
if [[ -n $LIVE_ISO ]]; then
    LIVE_DEVICE=$(resolve_parent_device "$LIVE_ISO")
else
    fail "could not locate the live ISO volume labeled VORPAL"
fi

if [[ $INSTALL_MODE == disk ]]; then
    [[ -b $DISK ]] || fail "not a block device: $DISK"
    [[ $(lsblk -dno TYPE "$DISK") == disk ]] || fail "target must be a whole-disk device: $DISK"

    if lsblk -nrpo MOUNTPOINT "$DISK" | awk 'NF { mounted = 1 } END { exit !mounted }'; then
        fail "target disk or one of its partitions is mounted: $DISK"
    fi
    [[ $(resolve_parent_device "$DISK") != "$LIVE_DEVICE" ]] \
        || fail "refusing to overwrite the live installation media"

    if [[ $ASSUME_YES -eq 0 ]]; then
        lsblk "$DISK"
        printf 'This will erase all data on %s. Type the exact disk path to continue: ' "$DISK"
        IFS= read -r CONFIRMATION
        [[ $CONFIRMATION == "$DISK" ]] || fail "disk confirmation did not match"
    fi
else
    [[ $ROOT_DIR == /* ]] || fail "root directory must be absolute: $ROOT_DIR"
    resolved_root=$(readlink -f "$ROOT_DIR" 2>/dev/null) \
        || fail "root directory does not exist: $ROOT_DIR"
    ROOT_DIR=$resolved_root
    [[ $ROOT_DIR != / ]] || fail "root directory cannot be /"
    TARGET=$ROOT_DIR
    findmnt -rn --mountpoint "$ROOT_DIR" >/dev/null \
        || fail "root directory is not a mountpoint: $ROOT_DIR"

    ROOT_SOURCE=$(findmnt -rn -o SOURCE --mountpoint "$ROOT_DIR")
    ROOT_FSTYPE=$(findmnt -rn -o FSTYPE --mountpoint "$ROOT_DIR")
    if ! awk -v fstype="$ROOT_FSTYPE" '$1 == fstype { found = 1 } END { exit !found }' /proc/filesystems; then
        fail "kernel cannot mount root filesystem type $ROOT_FSTYPE"
    fi
    ROOT_SOURCE_DEVICE=${ROOT_SOURCE%%\[*}
    case "$ROOT_SOURCE_DEVICE" in
        UUID=*) ROOT_SOURCE_DEVICE=$(blkid -U "${ROOT_SOURCE_DEVICE#UUID=}" 2>/dev/null || true) ;;
        LABEL=*) ROOT_SOURCE_DEVICE=$(blkid -L "${ROOT_SOURCE_DEVICE#LABEL=}" 2>/dev/null || true) ;;
    esac
    [[ -b $ROOT_SOURCE_DEVICE ]] || fail "root source is not a block device: $ROOT_SOURCE"
    ROOT_UUID=$(blkid -s UUID -o value "$ROOT_SOURCE_DEVICE" 2>/dev/null || true)
    [[ -n $ROOT_UUID ]] || fail "root filesystem has no UUID"

    BOOT_FSTYPE=$(findmnt -rn -o FSTYPE --mountpoint "$ROOT_DIR/boot" 2>/dev/null || true)
    [[ $BOOT_FSTYPE == vfat ]] || fail "$ROOT_DIR/boot must be a vfat mountpoint"
    ROOT_DEVICE=$(resolve_parent_device "$ROOT_SOURCE_DEVICE")
    [[ $ROOT_DEVICE != "$LIVE_DEVICE" ]] || fail "root filesystem is on the live installation media"

    if [[ $ASSUME_YES -eq 0 ]]; then
        if find "$ROOT_DIR" -mindepth 1 -maxdepth 1 \
            ! -name lost+found ! -name boot -print -quit | grep -q .; then
            fail "root directory is not empty; use --yes to continue"
        fi
        findmnt -R "$ROOT_DIR"
        printf 'Install Vorpal into %s? [y/N] ' "$ROOT_DIR"
        IFS= read -r CONFIRMATION
        [[ $CONFIRMATION == [yY] ]] || fail "installation confirmation was declined"
    fi
fi

if [[ -n $PASSWORD_FILE ]]; then
    [[ -r $PASSWORD_FILE ]] || fail "password file is not readable: $PASSWORD_FILE"
    USER_PASSWORD=
    IFS= read -r USER_PASSWORD < "$PASSWORD_FILE" || true
    ROOT_PASSWORD=$USER_PASSWORD
else
    read -r -s -p "Password for $INSTALL_USER: " USER_PASSWORD
    printf '\n'
    read -r -s -p "Confirm password for $INSTALL_USER: " USER_PASSWORD_CONFIRMATION
    printf '\n'
    [[ $USER_PASSWORD == "$USER_PASSWORD_CONFIRMATION" ]] || fail "user passwords do not match"

    read -r -s -p "Password for root: " ROOT_PASSWORD
    printf '\n'
    read -r -s -p "Confirm password for root: " ROOT_PASSWORD_CONFIRMATION
    printf '\n'
    [[ $ROOT_PASSWORD == "$ROOT_PASSWORD_CONFIRMATION" ]] || fail "root passwords do not match"
    unset USER_PASSWORD_CONFIRMATION ROOT_PASSWORD_CONFIRMATION
fi
[[ -n $USER_PASSWORD ]] || fail "user password must not be empty"
[[ -n $ROOT_PASSWORD ]] || fail "root password must not be empty"

USER_PASSWORD_HASH=$(printf '%s\n' "$USER_PASSWORD" | openssl passwd -6 -stdin)
ROOT_PASSWORD_HASH=$(printf '%s\n' "$ROOT_PASSWORD" | openssl passwd -6 -stdin)
unset USER_PASSWORD ROOT_PASSWORD

ISO_MOUNT=/run/vorpal-install/iso
SQUASH_MOUNT=/run/vorpal-install/rootfs
INSTALLER_FILES=/usr/lib/vorpal-install

if [[ $INSTALL_MODE == disk ]]; then
    SWAP_UPPER=${SWAP_SIZE^^}
    if [[ ! $SWAP_UPPER =~ ^([0-9]+)([GM])?$ ]]; then
        fail "swap size must be an integer number of MiB or GiB: $SWAP_SIZE"
    fi
    SWAP_NUMBER=$((10#${BASH_REMATCH[1]}))
    case "${BASH_REMATCH[2]}" in
        G) SWAP_MIB=$((SWAP_NUMBER * 1024)) ;;
        M|"") SWAP_MIB=$SWAP_NUMBER ;;
    esac
    ((SWAP_MIB > 0)) || fail "swap size must be greater than zero"

    DISK_MIB=$(( $(blockdev --getsize64 "$DISK") / 1024 / 1024 ))
    ROOT_MIB=$((DISK_MIB - 1 - 512 - SWAP_MIB - 1))
    ((ROOT_MIB >= 1024)) || fail "disk is too small for a 512 MiB EFI partition, root, and swap"
fi

for mount_path in "$ISO_MOUNT" "$SQUASH_MOUNT"; do
    mountpoint -q "$mount_path" && fail "mount path is already in use: $mount_path"
done
if [[ $INSTALL_MODE == disk ]]; then
    for mount_path in "$TARGET" "$TARGET/boot"; do
        mountpoint -q "$mount_path" && fail "mount path is already in use: $mount_path"
    done
fi

cleanup() {
    local mount_path
    if [[ $INSTALL_MODE == disk ]]; then
        for mount_path in "$TARGET/boot" "$TARGET"; do
            if mountpoint -q "$mount_path"; then
                umount "$mount_path" || true
            fi
        done
    fi
    for mount_path in "$SQUASH_MOUNT" "$ISO_MOUNT"; do
        if mountpoint -q "$mount_path"; then
            umount "$mount_path" || true
        fi
    done
}
trap cleanup EXIT
trap 'exit 130' INT TERM

mkdir -p "$ISO_MOUNT" "$SQUASH_MOUNT"
if [[ $INSTALL_MODE == disk ]]; then
    wipefs -a "$DISK"
    sfdisk --wipe always --label gpt "$DISK" <<EOF
size=512MiB, type=uefi, name=boot
size=${ROOT_MIB}MiB, type=linux, name=vorpal
type=swap, name=swap
EOF
    partx -u "$DISK" || true
    udevadm settle || true

    mapfile -t PARTITIONS < <(lsblk -lnpo NAME,TYPE "$DISK" | awk '$2 == "part" { print $1 }')
    [[ ${#PARTITIONS[@]} -eq 3 ]] || fail "expected three disk partitions, found ${#PARTITIONS[@]}"
    EFI_PARTITION=${PARTITIONS[0]}
    ROOT_PARTITION=${PARTITIONS[1]}
    SWAP_PARTITION=${PARTITIONS[2]}

    mkfs.vfat -F 32 -n boot "$EFI_PARTITION"
    mkfs.ext4 -F -L vorpal "$ROOT_PARTITION"
    mkswap -L swap "$SWAP_PARTITION"
    ROOT_UUID=$(blkid -s UUID -o value "$ROOT_PARTITION" 2>/dev/null || true)
    ROOT_FSTYPE=ext4
    DISK_SWAP_UUID=$(blkid -s UUID -o value "$SWAP_PARTITION" 2>/dev/null || true)
    [[ -n $ROOT_UUID ]] || fail "created root filesystem has no UUID"
    [[ -n $DISK_SWAP_UUID ]] || fail "created swap partition has no UUID"

    mkdir -p "$TARGET"
    mount "$ROOT_PARTITION" "$TARGET"
    mkdir -p "$TARGET/boot" "$TARGET/proc" "$TARGET/sys" "$TARGET/dev" "$TARGET/run" "$TARGET/tmp"
    mount "$EFI_PARTITION" "$TARGET/boot"
fi

mount -t iso9660 -o ro "$LIVE_ISO" "$ISO_MOUNT"
mount -t squashfs -o loop,ro "$ISO_MOUNT/vorpal/rootfs.squashfs" "$SQUASH_MOUNT"

write_fstab() {
    local target=$1 mount_target mount_fstype mount_uuid mount_path mount_options
    local swap_name swap_type swap_uuid
    {
        printf 'UUID=%s / %s defaults 0 1\n' "$ROOT_UUID" "$ROOT_FSTYPE"
        while read -r mount_target mount_fstype mount_uuid; do
            [[ -n $mount_target ]] || continue
            case "$mount_target" in
                *\\x*) fail "mount target contains an escaped path: $mount_target" ;;
            esac
            [[ $mount_target == "$target" ]] && continue
            case "$mount_target" in
                "$target"/*) mount_path=${mount_target#"$target"} ;;
                *) fail "submount is outside the installation root: $mount_target" ;;
            esac
            if [[ -z $mount_uuid || $mount_uuid == - ]]; then
                printf 'warning: skipping submount without a UUID: %s\n' "$mount_target" >&2
                continue
            fi
            mount_options=defaults
            [[ $mount_fstype == vfat ]] && mount_options=umask=0077
            printf 'UUID=%s %s %s %s 0 2\n' \
                "$mount_uuid" "$mount_path" "$mount_fstype" "$mount_options"
        done < <(findmnt -R -rn -o TARGET,FSTYPE,UUID "$target")

        if [[ $INSTALL_MODE == root ]]; then
            while read -r swap_name swap_type; do
                [[ $swap_type == partition ]] || continue
                [[ $swap_name == /dev/zram* ]] && continue
                swap_uuid=$(blkid -s UUID -o value "$swap_name" 2>/dev/null || true)
                if [[ -z $swap_uuid ]]; then
                    printf 'warning: skipping active swap without a UUID: %s\n' "$swap_name" >&2
                    continue
                fi
                printf 'UUID=%s none swap defaults 0 0\n' "$swap_uuid"
            done < <(swapon --noheadings --raw --show=NAME,TYPE)
        else
            printf 'UUID=%s none swap defaults 0 0\n' "$DISK_SWAP_UUID"
        fi
    } > "$target/etc/fstab"
}

install_to_target() {
    local TARGET=$1
    cp -a "$SQUASH_MOUNT/." "$TARGET/"
    if [[ -d $TARGET/var/lib/vorpal ]]; then
        chown -R 1000:1000 "$TARGET/var/lib/vorpal"
    fi

    mkdir -p "$TARGET/etc" "$TARGET/home"
    write_fstab "$TARGET"
printf '%s\n' "$INSTALL_HOSTNAME" > "$TARGET/etc/hostname"
tr -d '-' < /proc/sys/kernel/random/uuid > "$TARGET/etc/machine-id"
mkdir -p "$TARGET/boot" "$TARGET/proc" "$TARGET/sys" "$TARGET/dev" "$TARGET/run" "$TARGET/tmp"

if [[ $INSTALL_USER != vorpal ]] && {
    grep -q "^${INSTALL_USER}:" "$TARGET/etc/passwd" ||
        grep -q "^${INSTALL_USER}:" "$TARGET/etc/group"
}; then
    fail "username already exists in the live system: $INSTALL_USER"
fi
grep -q '^vorpal:x:1000:1000:' "$TARGET/etc/passwd" || fail "live image is missing the vorpal user"

rm -rf "$TARGET/etc/systemd/system/getty@.service.d" \
    "$TARGET/etc/systemd/system/serial-getty@.service.d"
rm -f "$TARGET/etc/systemd/system/multi-user.target.wants/vorpal-autologin@tty1.service" \
    "$TARGET/etc/systemd/system/graphical.target.wants/vorpal-autologin@tty1.service" \
    "$TARGET/etc/systemd/system/vorpal-autologin@.service" \
    "$TARGET/etc/systemd/system/multi-user.target.wants/vorpal-booted.service" \
    "$TARGET/etc/systemd/system/vorpal-booted.service" \
    "$TARGET/etc/tmpfiles.d/vorpal-home.conf"
mkdir -p "$TARGET/etc/systemd/system/getty.target.wants" \
    "$TARGET/etc/systemd/system/multi-user.target.wants"
ln -sfn /usr/lib/systemd/system/getty@.service \
    "$TARGET/etc/systemd/system/getty.target.wants/getty@tty1.service"
if [[ ! -e $TARGET/usr/lib/systemd/system/multi-user.target.wants/getty.target &&
    ! -e $TARGET/etc/systemd/system/multi-user.target.wants/getty.target ]]; then
    ln -s /usr/lib/systemd/system/getty.target \
        "$TARGET/etc/systemd/system/multi-user.target.wants/getty.target"
fi

awk -F: -v username="$INSTALL_USER" '
    BEGIN { OFS = ":" }
    $1 == "vorpal" && $3 == "1000" {
        $1 = username
        $6 = "/home/" username
    }
    { print }
' "$TARGET/etc/passwd" > "$TARGET/etc/passwd.tmp"
mv "$TARGET/etc/passwd.tmp" "$TARGET/etc/passwd"

awk -F: -v username="$INSTALL_USER" '
    BEGIN { OFS = ":" }
    $1 == "vorpal" && $3 == "1000" { $1 = username }
    $1 == "video" || $1 == "audio" || $1 == "input" {
        count = split($4, members, ",")
        updated = ""
        for (member_index = 1; member_index <= count; member_index++) {
            member = members[member_index] == "vorpal" ? username : members[member_index]
            if (member != "") {
                updated = updated == "" ? member : updated "," member
            }
        }
        $4 = updated
    }
    { print }
' "$TARGET/etc/group" > "$TARGET/etc/group.tmp"
mv "$TARGET/etc/group.tmp" "$TARGET/etc/group"

LOGIN_DAYS=$(( $(date +%s) / 86400 ))
USER_HASH=$USER_PASSWORD_HASH ROOT_HASH=$ROOT_PASSWORD_HASH LOGIN_DAYS=$LOGIN_DAYS \
    INSTALL_USER=$INSTALL_USER awk -F: '
        BEGIN { OFS = ":" }
        $1 == "root" {
            $2 = ENVIRON["ROOT_HASH"]
            $3 = ENVIRON["LOGIN_DAYS"]
            $4 = 0
            $5 = 99999
            $6 = 7
            $7 = ""
            $8 = ""
            $9 = ""
        }
        $1 == "vorpal" {
            $1 = ENVIRON["INSTALL_USER"]
            $2 = ENVIRON["USER_HASH"]
            $3 = ENVIRON["LOGIN_DAYS"]
            $4 = 0
            $5 = 99999
            $6 = 7
            $7 = ""
            $8 = ""
            $9 = ""
        }
        { print }
    ' "$TARGET/etc/shadow" > "$TARGET/etc/shadow.tmp"
mv "$TARGET/etc/shadow.tmp" "$TARGET/etc/shadow"
chmod 0600 "$TARGET/etc/shadow"
unset USER_PASSWORD_HASH ROOT_PASSWORD_HASH

mkdir -p "$TARGET/home/$INSTALL_USER"
chown 1000:1000 "$TARGET/home/$INSTALL_USER"
chmod 0700 "$TARGET/home/$INSTALL_USER"
if [[ -f $TARGET/etc/systemd/system/vorpal.service ]]; then
    sed -i "s/^User=vorpal$/User=$INSTALL_USER/" "$TARGET/etc/systemd/system/vorpal.service"
fi

mkdir -p "$TARGET/boot/EFI/BOOT" "$TARGET/boot/EFI/vorpal" "$TARGET/boot/vorpal"
cp "$INSTALLER_FILES/{efi_binary}" "$TARGET/boot/EFI/BOOT/{efi_binary}"
cp "$INSTALLER_FILES/vmlinuz" "$TARGET/boot/vorpal/vmlinuz"
cp "$INSTALLER_FILES/initrd.img" "$TARGET/boot/vorpal/initrd.img"
cat > "$TARGET/boot/EFI/vorpal/grub.cfg" <<EOF
set timeout=3
set default=0
menuentry "Vorpal Linux" {
    linux /vorpal/vmlinuz root=UUID=$ROOT_UUID rootfstype=$ROOT_FSTYPE rw quiet console=tty0 console={serial},115200
    initrd /vorpal/initrd.img
}
EOF

    sync
    if [[ $INSTALL_MODE == disk ]]; then
        umount "$TARGET/boot"
        umount "$TARGET"
    fi
}

install_to_target "$TARGET"
if [[ $INSTALL_MODE == disk ]]; then
    printf 'Vorpal installed to %s. Remove the installation media and reboot.\n' "$DISK"
else
    printf 'Installation complete. Unmount %s (umount -R %s) and reboot.\n' "$TARGET" "$TARGET"
fi
