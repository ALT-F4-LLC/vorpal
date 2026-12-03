use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{
        bc::Bc, elfutils::Elfutils, flex::Flex, get_env_key, kmod::Kmod, step, Artifact,
        ArtifactSource,
    },
    context::ConfigContext,
};
use anyhow::{bail, Result};
use indoc::formatdoc;

/// Artifact for a bootable Linux kernel, built from source.
#[derive(Default)]
pub struct LinuxKernel<'a> {
    bc: Option<&'a str>,
    config: Vec<&'a str>,
    elfutils: Option<&'a str>,
    flex: Option<&'a str>,
    kmod: Option<&'a str>,
}

impl<'a> LinuxKernel<'a> {
    /// Creates a builder for the pinned Linux kernel release.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `bc` artifact instead of building one.
    #[must_use]
    pub fn with_bc(mut self, bc: &'a str) -> Self {
        self.bc = Some(bc);
        self
    }

    /// Uses an existing elfutils artifact instead of building one.
    #[must_use]
    pub fn with_elfutils(mut self, elfutils: &'a str) -> Self {
        self.elfutils = Some(elfutils);
        self
    }

    /// Uses an existing Flex artifact instead of building one.
    #[must_use]
    pub fn with_flex(mut self, flex: &'a str) -> Self {
        self.flex = Some(flex);
        self
    }

    /// Uses an existing kmod artifact instead of building one.
    #[must_use]
    pub fn with_kmod(mut self, kmod: &'a str) -> Self {
        self.kmod = Some(kmod);
        self
    }

    /// Applies additional `CONFIG_*` assignments after the built-in settings.
    #[must_use]
    pub fn with_config(mut self, config: Vec<&'a str>) -> Self {
        self.config = config;
        self
    }

    /// Builds the Linux kernel artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, configuration override, or artifact fails.
    #[expect(
        clippy::too_many_lines,
        reason = "kernel configuration and module installation form one build step"
    )]
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let bc = match self.bc {
            Some(digest) => digest.to_string(),
            None => Bc::new().build(context).await?,
        };
        let elfutils = match self.elfutils {
            Some(digest) => digest.to_string(),
            None => Elfutils::new().build(context).await?,
        };
        let flex = match self.flex {
            Some(digest) => digest.to_string(),
            None => Flex::new().build(context).await?,
        };
        let kmod = match self.kmod {
            Some(digest) => digest.to_string(),
            None => Kmod::new().build(context).await?,
        };

        let (arch, kernel_image, serial_config, serial_console) = match context.get_system() {
            X8664Linux => (
                "x86",
                "arch/x86/boot/bzImage",
                "SERIAL_8250",
                "SERIAL_8250_CONSOLE",
            ),
            Aarch64Linux => (
                "arm64",
                "arch/arm64/boot/Image",
                "SERIAL_AMBA_PL011",
                "SERIAL_AMBA_PL011_CONSOLE",
            ),
            _ => anyhow::bail!("unsupported system for linux-kernel artifact"),
        };

        let (
            builtin_config_commands,
            module_config_commands,
            override_commands,
            override_check_commands,
        ) = kernel_config_commands(serial_config, serial_console, &self.config)?;

        let name = "linux-kernel";
        let version = "6.16.1";
        let source_name = "linux";
        let path = format!("https://sdk.vorpal.build/source/{source_name}-{version}.tar.xz");
        let source = ArtifactSource::new(source_name, &path).build();
        let elfutils_path = get_env_key(&elfutils);
        let kmod_path = get_env_key(&kmod);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/boot\"
            pushd ./source/{source_name}/{source_name}-{version}

            make ARCH={arch} defconfig
            {builtin_config_commands}
            scripts/config --disable CONFIG_MODULE_SIG
            scripts/config --disable CONFIG_DEBUG_INFO_BTF
            scripts/config --set-str CONFIG_SYSTEM_TRUSTED_KEYS \"\"
            scripts/config --set-str CONFIG_SYSTEM_REVOCATION_KEYS \"\"
            {module_config_commands}
            scripts/config --disable CONFIG_MODULE_COMPRESS
            scripts/config --disable CONFIG_MODULE_COMPRESS_GZIP
            scripts/config --disable CONFIG_MODULE_COMPRESS_XZ
            scripts/config --disable CONFIG_MODULE_COMPRESS_ZSTD
            {override_commands}
            make ARCH={arch} olddefconfig

            config_errors=\"\"
            for option in CGROUPS FHANDLE AUTOFS_FS TMPFS_POSIX_ACL TMPFS_XATTR \
                INOTIFY_USER SIGNALFD TIMERFD EPOLL NET UNIX INET IPV6 PACKET \
                SECCOMP SECCOMP_FILTER FW_LOADER MODULES MODULE_UNLOAD NETDEVICES \
                ETHERNET NET_VENDOR_REALTEK NET_VENDOR_INTEL INPUT_EVDEV VT \
                UNIX98_PTYS KEYS BLK_DEV_LOOP USER_NS NLS NLS_CODEPAGE_437 \
                DRM DRM_KMS_HELPER DRM_GEM_SHMEM_HELPER DRM_QXL DRM_TTM_HELPER \
                DRM_FBDEV_EMULATION SYSFB_SIMPLEFB FRAMEBUFFER_CONSOLE \
                DRM_VIRTIO_GPU VIRTIO_INPUT; do
                if ! grep -qx \"CONFIG_$option=y\" .config; then
                    config_errors=\"$config_errors CONFIG_$option=y\"
                fi
            done
            for option in R8169 REALTEK_PHY E1000 E1000E IGB IGC; do
                if ! grep -qx \"CONFIG_$option=m\" .config; then
                    config_errors=\"$config_errors CONFIG_$option=m\"
                fi
            done
            {override_check_commands}
            if [ -n \"$config_errors\" ]; then
                echo \"kernel options did not resolve as requested:$config_errors\" >&2
                exit 1
            fi
            if grep -Eq '^CONFIG_MODULE_COMPRESS(_[A-Z0-9_]+)?=' .config; then
                echo \"kernel module compression remains enabled\" >&2
                exit 1
            fi

            export PKG_CONFIG_PATH=\"{elfutils_path}/lib/pkgconfig\"
            make ARCH={arch} \
                HOSTCFLAGS=\"-I{elfutils_path}/include\" \
                HOSTLDFLAGS=\"-L{elfutils_path}/lib -Wl,-rpath,{elfutils_path}/lib\" \
                -j$(nproc)
            LD_LIBRARY_PATH=\"{kmod_path}/lib\" \
                make ARCH={arch} modules_install \
                DEPMOD=\"{kmod_path}/sbin/depmod\" \
                INSTALL_MOD_PATH=\"$VORPAL_OUTPUT\" \
                INSTALL_MOD_STRIP=1

            KERNEL_RELEASE=$(make ARCH={arch} -s kernelrelease)
            srctree=\"$PWD\" objtree=\"$PWD\" SRCARCH={arch} MAKE=\"make\" \
                CC=\"${{CC:-gcc}}\" HOSTCC=\"${{HOSTCC:-gcc}}\" \
                ./scripts/package/install-extmod-build \"$VORPAL_OUTPUT/build\"
            rm -f \"$VORPAL_OUTPUT/lib/modules/$KERNEL_RELEASE/build\" \
                \"$VORPAL_OUTPUT/lib/modules/$KERNEL_RELEASE/source\"
            test -s \"$VORPAL_OUTPUT/build/Module.symvers\"
            test -s \"$VORPAL_OUTPUT/build/include/config/kernel.release\"
            test -s \"$VORPAL_OUTPUT/lib/modules/$KERNEL_RELEASE/modules.dep\"
            if ! find \"$VORPAL_OUTPUT/lib/modules/$KERNEL_RELEASE\" -type f -name '*.ko' -print -quit | grep -q .; then
                echo \"no uncompressed kernel modules were installed\" >&2
                exit 1
            fi
            if find \"$VORPAL_OUTPUT/lib/modules/$KERNEL_RELEASE\" -type f -name '*.ko.*' -print -quit | grep -q .; then
                echo \"compressed kernel modules were installed\" >&2
                exit 1
            fi

            cp {kernel_image} \"$VORPAL_OUTPUT/boot/vmlinuz\"
            cp .config \"$VORPAL_OUTPUT/boot/config\"
            cp System.map \"$VORPAL_OUTPUT/boot/System.map\"",
        };
        let step_artifacts = vec![bc, elfutils, flex, kmod];
        let steps = vec![step::shell(context, &step_artifacts, &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}

fn kernel_config_commands(
    serial_config: &str,
    serial_console: &str,
    overrides: &[&str],
) -> Result<(String, String, String, String)> {
    let config_options = [
        "BLK_DEV_INITRD",
        "RD_GZIP",
        "DEVTMPFS",
        "DEVTMPFS_MOUNT",
        "BLK_DEV_LOOP",
        "NLS",
        "NLS_CODEPAGE_437",
        "SQUASHFS",
        "SQUASHFS_XZ",
        "SQUASHFS_ZLIB",
        "OVERLAY_FS",
        "ISO9660_FS",
        "JOLIET",
        "ZISOFS",
        "BLK_DEV_SR",
        "ATA",
        "SATA_AHCI",
        "ATA_PIIX",
        "BLK_DEV_NVME",
        "USB_SUPPORT",
        "USB_XHCI_HCD",
        "USB_EHCI_HCD",
        "USB_STORAGE",
        "USB_UAS",
        "VIRTIO_PCI",
        "VIRTIO_BLK",
        "VIRTIO_NET",
        "SCSI_VIRTIO",
        "EFI",
        "EFI_STUB",
        "DRM",
        "DRM_KMS_HELPER",
        "DRM_GEM_SHMEM_HELPER",
        "DRM_SIMPLEDRM",
        "DRM_FBDEV_EMULATION",
        "SYSFB_SIMPLEFB",
        "FRAMEBUFFER_CONSOLE",
        "DRM_BOCHS",
        // Selects DRM_TTM_HELPER, which nvidia-drm needs for its fbdev support.
        "DRM_QXL",
        "DRM_VIRTIO_GPU",
        "VIRTIO_INPUT",
        serial_config,
        serial_console,
        "CGROUPS",
        "FHANDLE",
        "AUTOFS_FS",
        "TMPFS_POSIX_ACL",
        "TMPFS_XATTR",
        "INOTIFY_USER",
        "SIGNALFD",
        "TIMERFD",
        "EPOLL",
        "NET",
        "UNIX",
        "INET",
        "IPV6",
        "PACKET",
        "SECCOMP",
        "SECCOMP_FILTER",
        "FW_LOADER",
        "MODULES",
        "MODULE_UNLOAD",
        "NETDEVICES",
        "ETHERNET",
        "NET_VENDOR_REALTEK",
        "NET_VENDOR_INTEL",
        "USER_NS",
        "INPUT_EVDEV",
        "VT",
        "UNIX98_PTYS",
        "KEYS",
    ];
    let builtin_config_commands = config_options
        .iter()
        .map(|option| format!("scripts/config --enable CONFIG_{option}"))
        .collect::<Vec<_>>()
        .join("\n");
    let module_options = ["R8169", "REALTEK_PHY", "E1000", "E1000E", "IGB", "IGC"];
    let module_config_commands = module_options
        .iter()
        .map(|option| format!("scripts/config --module CONFIG_{option}"))
        .collect::<Vec<_>>()
        .join("\n");
    let override_commands = overrides
        .iter()
        .map(|line| config_command(line))
        .collect::<Result<Vec<_>>>()?
        .join("\n");
    let override_check_commands = overrides
        .iter()
        .map(|line| config_check_command(line))
        .collect::<Result<Vec<_>>>()?
        .join("\n");

    Ok((
        builtin_config_commands,
        module_config_commands,
        override_commands,
        override_check_commands,
    ))
}

fn config_command(config: &str) -> Result<String> {
    let (key, value) = config_parts(config)?;

    match value {
        "y" => Ok(format!("scripts/config --enable {key}")),
        "m" => Ok(format!("scripts/config --module {key}")),
        "n" => Ok(format!("scripts/config --disable {key}")),
        quoted if quoted.len() >= 2 && quoted.starts_with('"') && quoted.ends_with('"') => {
            Ok(format!(
                "scripts/config --set-str {key} {}",
                shell_quote(&quoted[1..quoted.len() - 1])
            ))
        }
        _ => bail!("invalid kernel config value in override: {config:?}"),
    }
}

fn config_check_command(config: &str) -> Result<String> {
    let (key, value) = config_parts(config)?;
    if value == "n" {
        return Ok(format!(
            "if grep -q '^{key}=' .config; then config_errors=\"$config_errors {key}\"; fi"
        ));
    }

    let expected = if value == "y" || value == "m" {
        format!("{key}={value}")
    } else {
        config.to_string()
    };
    Ok(format!(
        "if ! grep -Fqx -- {} .config; then config_errors=\"$config_errors {key}\"; fi",
        shell_quote(&expected)
    ))
}

fn config_parts(config: &str) -> Result<(&str, &str)> {
    let Some((key, value)) = config.split_once('=') else {
        bail!("invalid kernel config override: {config:?}");
    };
    let Some(suffix) = key.strip_prefix("CONFIG_") else {
        bail!("kernel config override must start with CONFIG_: {config:?}");
    };
    if suffix.is_empty()
        || !suffix.chars().all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        })
    {
        bail!("invalid kernel config symbol: {key:?}");
    }
    if value.starts_with('"') && value.ends_with('"') {
        if value.len() < 2 {
            bail!("invalid kernel config value in override: {config:?}");
        }
        let string_value = &value[1..value.len() - 1];
        if string_value.contains('\n') || string_value.contains('\r') {
            bail!("kernel config string cannot contain a newline: {config:?}");
        }
        return Ok((key, value));
    }
    if !matches!(value, "y" | "m" | "n") {
        bail!("invalid kernel config value in override: {config:?}");
    }

    Ok((key, value))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::{config_check_command, config_command};
    use std::error::Error;

    #[test]
    fn config_check_requires_exact_y_and_m_lines() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            config_check_command("CONFIG_FOO=y")?,
            "if ! grep -Fqx -- 'CONFIG_FOO=y' .config; then config_errors=\"$config_errors CONFIG_FOO\"; fi"
        );
        assert_eq!(
            config_check_command("CONFIG_BAR=m")?,
            "if ! grep -Fqx -- 'CONFIG_BAR=m' .config; then config_errors=\"$config_errors CONFIG_BAR\"; fi"
        );
        Ok(())
    }

    #[test]
    fn config_check_accepts_disabled_or_absent_n_values() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            config_check_command("CONFIG_FOO=n")?,
            "if grep -q '^CONFIG_FOO=' .config; then config_errors=\"$config_errors CONFIG_FOO\"; fi"
        );
        Ok(())
    }

    #[test]
    fn config_check_matches_quoted_strings_literally() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            config_check_command("CONFIG_FOO=\"value.*'quoted\"")?,
            "if ! grep -Fqx -- 'CONFIG_FOO=\"value.*'\\''quoted\"' .config; then config_errors=\"$config_errors CONFIG_FOO\"; fi"
        );
        assert_eq!(
            config_command("CONFIG_FOO=\"value.*'quoted\"")?,
            "scripts/config --set-str CONFIG_FOO 'value.*'\\''quoted'"
        );
        Ok(())
    }
}
