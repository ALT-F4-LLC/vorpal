use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{
        busybox::Busybox, flex::Flex, get_env_key, grub::Grub, mtools::Mtools, rsync::Rsync,
        script_utils::shell_quote, squashfs_tools::SquashfsTools, step, xorriso::Xorriso, Artifact,
    },
    context::ConfigContext,
};
use anyhow::{bail, Result};
use indoc::formatdoc;

/// Packages a Vorpal OS filesystem as a hybrid BIOS and UEFI ISO image.
pub struct IsoImage<'a> {
    aliases: Vec<&'a str>,
    busybox: Option<&'a str>,
    grub: Option<&'a str>,
    mtools: Option<&'a str>,
    name: &'a str,
    os: &'a str,
    rsync: Option<&'a str>,
    squashfs_tools: Option<&'a str>,
    xorriso: Option<&'a str>,
}

impl<'a> IsoImage<'a> {
    /// Creates an ISO image named `name` from the Vorpal OS artifact `os`.
    #[must_use]
    pub fn new(name: &'a str, os: &'a str) -> Self {
        Self {
            aliases: vec![],
            busybox: None,
            grub: None,
            mtools: None,
            name,
            os,
            rsync: None,
            squashfs_tools: None,
            xorriso: None,
        }
    }

    /// Sets aliases to register alongside the ISO image.
    #[must_use]
    pub fn with_aliases(mut self, aliases: Vec<&'a str>) -> Self {
        self.aliases = aliases;
        self
    }

    /// Uses an existing `BusyBox` artifact instead of building one.
    #[must_use]
    pub fn with_busybox(mut self, busybox: &'a str) -> Self {
        self.busybox = Some(busybox);
        self
    }

    /// Uses an existing GRUB artifact instead of building one.
    #[must_use]
    pub fn with_grub(mut self, grub: &'a str) -> Self {
        self.grub = Some(grub);
        self
    }

    /// Uses an existing mtools artifact instead of building one.
    #[must_use]
    pub fn with_mtools(mut self, mtools: &'a str) -> Self {
        self.mtools = Some(mtools);
        self
    }

    /// Uses an existing rsync artifact instead of building one.
    #[must_use]
    pub fn with_rsync(mut self, rsync: &'a str) -> Self {
        self.rsync = Some(rsync);
        self
    }

    /// Uses existing `SquashFS` tools instead of building them.
    #[must_use]
    pub fn with_squashfs_tools(mut self, squashfs_tools: &'a str) -> Self {
        self.squashfs_tools = Some(squashfs_tools);
        self
    }

    /// Uses an existing xorriso artifact instead of building one.
    #[must_use]
    pub fn with_xorriso(mut self, xorriso: &'a str) -> Self {
        self.xorriso = Some(xorriso);
        self
    }

    /// Builds the ISO image.
    ///
    /// # Errors
    ///
    /// Returns an error if the name, dependency, or artifact is invalid.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        validate_name(self.name)?;
        let busybox = if let Some(digest) = self.busybox {
            digest.to_string()
        } else {
            Busybox::new().build(context).await?
        };
        let grub = if let Some(digest) = self.grub {
            digest.to_string()
        } else {
            let flex = Flex::new().build(context).await?;
            Grub::new().with_flex(&flex).build(context).await?
        };
        let mtools = if let Some(digest) = self.mtools {
            digest.to_string()
        } else {
            Mtools::new().build(context).await?
        };
        let rsync = if let Some(digest) = self.rsync {
            digest.to_string()
        } else {
            Rsync::new().build(context).await?
        };
        let squashfs_tools = if let Some(digest) = self.squashfs_tools {
            digest.to_string()
        } else {
            SquashfsTools::new().build(context).await?
        };
        let xorriso = if let Some(digest) = self.xorriso {
            digest.to_string()
        } else {
            Xorriso::new().build(context).await?
        };
        let (serial, efi_platform, efi_binary, bios) = match context.get_system() {
            X8664Linux => ("ttyS0", "x86_64-efi", "BOOTX64.EFI", true),
            Aarch64Linux => ("ttyAMA0", "arm64-efi", "BOOTAA64.EFI", false),
            _ => bail!("unsupported system for iso-image artifact"),
        };
        let installer_script = include_str!("vorpal-install.sh")
            .replace("{serial}", serial)
            .replace("{efi_binary}", efi_binary);
        let busybox_path = get_env_key(&busybox);
        let grub_path = get_env_key(&grub);
        let mtools_path = get_env_key(&mtools);
        let os_path = get_env_key(self.os);
        let rsync_path = get_env_key(&rsync);
        let squashfs_tools_path = get_env_key(&squashfs_tools);
        let xorriso_path = get_env_key(&xorriso);
        let script = render_script(&IsoImageBuildPaths {
            busybox: &busybox_path,
            grub: &grub_path,
            mtools: &mtools_path,
            name: self.name,
            os: &os_path,
            rsync: &rsync_path,
            squashfs_tools: &squashfs_tools_path,
            xorriso: &xorriso_path,
            serial,
            efi_platform,
            efi_binary,
            bios,
            installer_script: &installer_script,
            x86_64: context.get_system() == X8664Linux,
        });
        let step = step::shell(
            context,
            &[
                busybox,
                grub,
                mtools,
                rsync,
                squashfs_tools,
                xorriso,
                self.os.to_string(),
            ],
            &[],
            script,
            &[],
        )
        .await?;

        Artifact::new(self.name, vec![step], vec![Aarch64Linux, X8664Linux])
            .with_aliases(self.aliases.into_iter().map(String::from).collect())
            .build(context)
            .await
    }
}

#[derive(Clone, Copy)]
struct IsoImageBuildPaths<'a> {
    busybox: &'a str,
    grub: &'a str,
    mtools: &'a str,
    name: &'a str,
    os: &'a str,
    rsync: &'a str,
    squashfs_tools: &'a str,
    xorriso: &'a str,
    serial: &'a str,
    efi_platform: &'a str,
    efi_binary: &'a str,
    bios: bool,
    installer_script: &'a str,
    x86_64: bool,
}

fn render_script(paths: &IsoImageBuildPaths<'_>) -> String {
    let IsoImageBuildPaths {
        busybox,
        grub,
        mtools,
        name,
        os,
        rsync,
        squashfs_tools,
        xorriso,
        serial,
        efi_platform,
        efi_binary,
        bios,
        installer_script,
        x86_64,
    } = *paths;
    let early_microcode_script = if x86_64 {
        r#"if [ -d "$ROOT/usr/lib/firmware/amd-ucode" ]; then
    EARLY_UCODE_TREE="$PWD/early-microcode"
    EARLY_UCODE_CPIO="$PWD/early-microcode.cpio"
    mkdir -p "$EARLY_UCODE_TREE/kernel/x86/microcode"
    cat "$ROOT/usr/lib/firmware/amd-ucode"/microcode_amd*.bin \
        > "$EARLY_UCODE_TREE/kernel/x86/microcode/AuthenticAMD.bin"
    pushd "$EARLY_UCODE_TREE"
    find . | "$BUSYBOX/bin/busybox" cpio -o -H newc > "$EARLY_UCODE_CPIO"
    popd
    cat "$EARLY_UCODE_CPIO" "$ISO/boot/initrd.img" \
        > "$ISO/boot/initrd.img.with-microcode"
    mv "$ISO/boot/initrd.img.with-microcode" "$ISO/boot/initrd.img"
fi"#
        .to_string()
    } else {
        String::new()
    };
    let header = formatdoc! {"
        BUSYBOX={}
        GRUB={}
        MTOOLS={}
        NAME={}
        OS={}
        RSYNC={}
        SQUASHFS_TOOLS={}
        XORRISO={}
        EFI_PLATFORM={}
        EFI_BINARY={}
        BIOS_MODE={}
        INSTALLER_SCRIPT={}
        ROOT=\"$PWD/rootfs\"
        ISO=\"$PWD/iso\"
        INITRAMFS=\"$PWD/initramfs\"
        ",
        shell_quote(busybox),
        shell_quote(grub),
        shell_quote(mtools),
        shell_quote(name),
        shell_quote(os),
        shell_quote(rsync),
        shell_quote(squashfs_tools),
        shell_quote(xorriso),
        shell_quote(efi_platform),
        shell_quote(efi_binary),
        if bios { "enabled" } else { "disabled" },
        shell_quote(installer_script),
    };
    let template = include_str!("iso_image.sh")
        .replace("@EARLY_MICROCODE@", &early_microcode_script)
        .replace("@SERIAL@", serial);
    format!("{header}\n{template}")
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("ISO image name must not be empty");
    }
    if name != name.to_lowercase() {
        bail!("ISO image name must be lowercase: '{name}'");
    }
    for character in name.chars() {
        if !matches!(character, 'a'..='z' | '0'..='9' | '-' | '.' | '_') {
            bail!(
                "ISO image name has invalid character '{character}': '{name}'. \
                 Allowed: lowercase letters, digits, and - . _"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{render_script, validate_name, IsoImageBuildPaths};
    use crate::artifact::script_utils::has_unexpanded_template_token;
    use std::{
        error::Error,
        io::Write,
        process::{Command, Stdio},
    };

    #[test]
    fn accepts_lowercase_iso_names() {
        assert!(validate_name("vorpal-iso.image_1").is_ok());
    }

    #[test]
    fn rejects_invalid_iso_names() {
        assert!(validate_name("Vorpal").is_err());
        assert!(validate_name("vorpal iso").is_err());
        assert!(validate_name("").is_err());
    }

    #[test]
    fn generated_desktop_scripts_expand_serial_and_parse_with_bash() -> Result<(), Box<dyn Error>> {
        for (serial, platform, binary, bios, x86_64) in [
            ("ttyS0", "x86_64-efi", "BOOTX64.EFI", true, true),
            ("ttyAMA0", "arm64-efi", "BOOTAA64.EFI", false, false),
        ] {
            let paths = IsoImageBuildPaths {
                busybox: "/busybox",
                grub: "/grub",
                mtools: "/mtools",
                name: "vorpal-iso-desktop",
                os: "/vorpal-os",
                rsync: "/rsync",
                squashfs_tools: "/squashfs-tools",
                xorriso: "/xorriso",
                serial,
                efi_platform: platform,
                efi_binary: binary,
                bios,
                installer_script: "#!/usr/bin/env bash\necho test",
                x86_64,
            };
            let script = render_script(&paths);
            assert!(script.contains(&format!("console={serial},115200")));
            assert!(!has_unexpanded_template_token(&script));
            let mut child = Command::new("bash")
                .arg("-n")
                .stdin(Stdio::piped())
                .spawn()?;
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| std::io::Error::other("missing shell stdin"))?;
            stdin.write_all(script.as_bytes())?;
            drop(stdin);
            assert!(child.wait()?.success());
        }
        Ok(())
    }
}
