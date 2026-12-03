use std::collections::BTreeSet;

use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{
        bubblewrap::Bubblewrap, cpython::Cpython, dbus_broker::DbusBroker, dosfstools::Dosfstools,
        e2fsprogs::E2fsprogs, elfutils::Elfutils, expat::Expat, flex::Flex, get_env_key,
        kmod::Kmod, libcap::Libcap, libglvnd::Libglvnd, libxcrypt::Libxcrypt,
        linux_firmware::LinuxFirmware, linux_kernel::LinuxKernel, linux_pam::LinuxPam,
        linux_vorpal_slim::LinuxVorpalSlim, mesa::Mesa, meson::Meson, ninja::Ninja,
        nvidia_driver::NvidiaDriver, pkg_config::PkgConfig, rsync::Rsync, step, systemd::Systemd,
        util_linux_login::UtilLinuxLogin, Artifact,
    },
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

use super::script_utils::shell_quote;

/// The package and kernel-option set for a Vorpal operating system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VorpalOsFlavour {
    /// Minimal build host with systemd and the core Vorpal services.
    Builder,
    /// Server-oriented kernel support without desktop graphics and peripherals.
    Server,
    /// Server support plus the desktop drivers and graphics stack.
    Desktop,
}

/// Builder for a root filesystem assembled from a Vorpal OS flavour.
pub struct VorpalOs<'a> {
    aliases: Vec<&'a str>,
    artifacts: Vec<&'a str>,
    flavour: VorpalOsFlavour,
    kernel_config: Vec<&'a str>,
    name: &'a str,
    overlays: Vec<&'a str>,
    store_artifacts: Vec<&'a str>,
}

impl<'a> VorpalOs<'a> {
    /// Creates a Vorpal operating-system artifact named `name`.
    #[must_use]
    pub fn new(name: &'a str, flavour: VorpalOsFlavour) -> Self {
        Self {
            aliases: vec![],
            artifacts: vec![],
            flavour,
            kernel_config: vec![],
            name,
            overlays: vec![],
            store_artifacts: vec![],
        }
    }

    /// Sets aliases to register alongside the operating-system artifact.
    #[must_use]
    pub fn with_aliases(mut self, aliases: Vec<&'a str>) -> Self {
        self.aliases = aliases;
        self
    }

    /// Adds artifacts whose binaries are linked into `/usr/local/bin`.
    #[must_use]
    pub fn with_artifacts(mut self, artifacts: Vec<&'a str>) -> Self {
        self.artifacts = artifacts;
        self
    }

    /// Adds overlays after the flavour's built-in overlays.
    #[must_use]
    pub fn with_overlays(mut self, overlays: Vec<&'a str>) -> Self {
        self.overlays = overlays;
        self
    }

    /// Pre-loads these artifacts and their full dependency closure into the Vorpal store.
    #[must_use]
    pub fn with_store_artifacts(mut self, artifacts: Vec<&'a str>) -> Self {
        self.store_artifacts = artifacts;
        self
    }

    /// Appends kernel configuration overrides after the flavour defaults.
    #[must_use]
    pub fn with_kernel_config(mut self, config: Vec<&'a str>) -> Self {
        self.kernel_config = config;
        self
    }

    /// Builds the operating-system root filesystem.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, or artifact fails to build.
    #[expect(
        clippy::too_many_lines,
        reason = "the OS overlay and root-filesystem assembly are one build step"
    )]
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let linux_vorpal_slim = LinuxVorpalSlim::new().build(context).await?;
        let bc = crate::artifact::bc::Bc::new().build(context).await?;
        let elfutils = Elfutils::new().build(context).await?;
        let flex = Flex::new().build(context).await?;
        let kmod = Kmod::new().build(context).await?;
        let rsync = Rsync::new().build(context).await?;
        let mut config = kernel_config(self.flavour, context.get_system());
        config.extend(self.kernel_config);
        let kernel = LinuxKernel::new()
            .with_bc(&bc)
            .with_elfutils(&elfutils)
            .with_flex(&flex)
            .with_kmod(&kmod)
            .with_config(config)
            .build(context)
            .await?;

        let cpython = Cpython::new().build(context).await?;
        let meson = Meson::new().with_cpython(&cpython).build(context).await?;
        let ninja = Ninja::new().build(context).await?;
        let pkg_config = PkgConfig::new().build(context).await?;
        let libxcrypt = Libxcrypt::new().build(context).await?;
        let libcap = Libcap::new().build(context).await?;
        let expat = Expat::new().build(context).await?;
        let linux_pam = LinuxPam::new()
            .with_cpython(&cpython)
            .with_meson(&meson)
            .with_ninja(&ninja)
            .with_pkg_config(&pkg_config)
            .with_libxcrypt(&libxcrypt)
            .build(context)
            .await?;
        let systemd = Systemd::new()
            .with_cpython(&cpython)
            .with_meson(&meson)
            .with_ninja(&ninja)
            .with_pkg_config(&pkg_config)
            .with_libcap(&libcap)
            .with_libxcrypt(&libxcrypt)
            .with_linux_pam(&linux_pam)
            .with_kmod(&kmod)
            .build(context)
            .await?;
        let dbus_broker = DbusBroker::new()
            .with_cpython(&cpython)
            .with_meson(&meson)
            .with_ninja(&ninja)
            .with_pkg_config(&pkg_config)
            .with_expat(&expat)
            .with_systemd(&systemd)
            .build(context)
            .await?;
        let e2fsprogs = E2fsprogs::new().build(context).await?;
        let dosfstools = Dosfstools::new().build(context).await?;
        let bubblewrap = Bubblewrap::new()
            .with_cpython(&cpython)
            .with_libcap(&libcap)
            .with_meson(&meson)
            .with_ninja(&ninja)
            .with_pkg_config(&pkg_config)
            .build(context)
            .await?;
        let util_linux_login = UtilLinuxLogin::new()
            .with_linux_pam(&linux_pam)
            .with_libxcrypt(&libxcrypt)
            .build(context)
            .await?;

        let mut own_overlays = vec![
            linux_pam,
            dbus_broker,
            e2fsprogs,
            dosfstools,
            bubblewrap,
            util_linux_login,
        ];
        if self.flavour == VorpalOsFlavour::Desktop {
            let libglvnd = Libglvnd::new()
                .with_cpython(&cpython)
                .with_meson(&meson)
                .with_ninja(&ninja)
                .with_pkg_config(&pkg_config)
                .build(context)
                .await?;
            let mesa = Mesa::new()
                .with_cpython(&cpython)
                .with_elfutils(&elfutils)
                .with_expat(&expat)
                .with_flex(&flex)
                .with_libglvnd(&libglvnd)
                .with_meson(&meson)
                .with_ninja(&ninja)
                .with_pkg_config(&pkg_config)
                .build(context)
                .await?;
            own_overlays.extend([libglvnd, mesa]);
            if context.get_system() == X8664Linux {
                own_overlays.push(
                    NvidiaDriver::new(&kernel)
                        .with_kmod(&kmod)
                        .build(context)
                        .await?,
                );
            }
        }
        let firmware = LinuxFirmware::new()
            .with_paths(firmware_paths(self.flavour))
            .build(context)
            .await?;
        let mut overlays = own_overlays;
        overlays.extend(self.overlays.iter().map(std::string::ToString::to_string));

        let store_artifacts = collect_store_artifact_closure(&self.store_artifacts, |digest| {
            context.get_artifact(digest).map(|artifact| {
                artifact
                    .steps
                    .into_iter()
                    .flat_map(|step| step.artifacts)
                    .collect()
            })
        })?;
        let linux_vorpal_slim_path = get_env_key(&linux_vorpal_slim);
        let kernel_path = get_env_key(&kernel);
        let kmod_path = get_env_key(&kmod);
        let rsync_path = get_env_key(&rsync);
        let systemd_path = get_env_key(&systemd);
        let firmware_path = get_env_key(&firmware);
        let overlay_paths = overlays
            .iter()
            .map(|digest| get_env_key(digest))
            .collect::<Vec<_>>()
            .join(" ");
        let artifact_list = self.artifacts.join(" ");
        let store_artifact_list = store_artifacts
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        let store_prefix = format!(
            "var/lib/vorpal/store/artifact/output/{}",
            context.get_artifact_namespace()
        );
        let paths = VorpalOsBuildPaths {
            linux_vorpal_slim: &linux_vorpal_slim_path,
            kernel: &kernel_path,
            kmod: &kmod_path,
            rsync: &rsync_path,
            systemd: &systemd_path,
            firmware: &firmware_path,
            overlays: &overlay_paths,
            artifacts: &artifact_list,
            store_artifacts: &store_artifact_list,
            store_prefix: &store_prefix,
            serial: match context.get_system() {
                X8664Linux => "ttyS0",
                Aarch64Linux => "ttyAMA0",
                _ => anyhow::bail!("unsupported system for vorpal-os artifact"),
            },
        };
        let script = render_script(&paths);
        let mut step_artifacts = vec![
            linux_vorpal_slim,
            kernel,
            kmod,
            rsync,
            systemd,
            firmware,
            cpython,
            meson,
            ninja,
            pkg_config,
            elfutils,
            flex,
            libxcrypt,
            libcap,
            expat,
        ];
        step_artifacts.extend(overlays);
        step_artifacts.extend(self.artifacts.iter().map(std::string::ToString::to_string));
        step_artifacts.extend(store_artifacts);
        let step = step::shell(context, &step_artifacts, &[], script, &[]).await?;

        Artifact::new(self.name, vec![step], vec![Aarch64Linux, X8664Linux])
            .with_aliases(self.aliases.into_iter().map(String::from).collect())
            .build(context)
            .await
    }
}

#[derive(Clone, Copy)]
struct VorpalOsBuildPaths<'a> {
    linux_vorpal_slim: &'a str,
    kernel: &'a str,
    kmod: &'a str,
    rsync: &'a str,
    systemd: &'a str,
    firmware: &'a str,
    overlays: &'a str,
    artifacts: &'a str,
    store_artifacts: &'a str,
    store_prefix: &'a str,
    serial: &'a str,
}

fn render_script(paths: &VorpalOsBuildPaths<'_>) -> String {
    let VorpalOsBuildPaths {
        linux_vorpal_slim,
        kernel,
        kmod,
        rsync,
        systemd,
        firmware,
        overlays,
        artifacts,
        store_artifacts,
        store_prefix,
        serial,
    } = *paths;
    let header = formatdoc! {"
        LINUX_VORPAL_SLIM={}
        KERNEL={}
        KMOD={}
        RSYNC={}
        SYSTEMD={}
        FIRMWARE={}
        OVERLAYS={}
        ARTIFACTS={}
        STORE_ARTIFACTS={}
        STORE_PREFIX={}
        SERIAL={}
        ROOT=\"$VORPAL_OUTPUT\"

        ",
        shell_quote(linux_vorpal_slim),
        shell_quote(kernel),
        shell_quote(kmod),
        shell_quote(rsync),
        shell_quote(systemd),
        shell_quote(firmware),
        shell_quote(overlays),
        shell_quote(artifacts),
        shell_quote(store_artifacts),
        shell_quote(store_prefix),
        shell_quote(serial),
    };
    format!("{header}\n{}", include_str!("vorpal_os.sh"))
}

fn kernel_config(
    flavour: VorpalOsFlavour,
    system: crate::api::artifact::ArtifactSystem,
) -> Vec<&'static str> {
    if flavour == VorpalOsFlavour::Builder {
        return vec![];
    }

    let mut config = vec![
        "CONFIG_VIRTUALIZATION=y",
        "CONFIG_VFIO=m",
        "CONFIG_VFIO_PCI=m",
        "CONFIG_VHOST_NET=m",
        "CONFIG_TUN=m",
        "CONFIG_MEMCG=y",
        "CONFIG_CGROUP_BPF=y",
        "CONFIG_BPF_SYSCALL=y",
        "CONFIG_CGROUP_DEVICE=y",
        "CONFIG_CGROUP_FREEZER=y",
        "CONFIG_CGROUP_SCHED=y",
        "CONFIG_BLK_CGROUP=y",
        "CONFIG_CPUSETS=y",
        "CONFIG_POSIX_MQUEUE=y",
        "CONFIG_VETH=m",
        "CONFIG_BRIDGE=m",
        "CONFIG_BRIDGE_NETFILTER=m",
        "CONFIG_MACVLAN=m",
        "CONFIG_IPVLAN=m",
        "CONFIG_VXLAN=m",
        "CONFIG_DUMMY=m",
        "CONFIG_WIREGUARD=m",
        "CONFIG_NF_TABLES=m",
        "CONFIG_NFT_NAT=m",
        "CONFIG_NFT_MASQ=m",
        "CONFIG_NFT_CT=m",
        "CONFIG_NF_NAT=m",
        "CONFIG_IP_NF_NAT=m",
        "CONFIG_IP_NF_TARGET_MASQUERADE=m",
        "CONFIG_NETFILTER_XT_MATCH_ADDRTYPE=m",
        "CONFIG_NETFILTER_XT_MATCH_CONNTRACK=m",
        "CONFIG_NETFILTER_XT_MARK=m",
        "CONFIG_NETFILTER_ADVANCED=y",
        "CONFIG_NF_TABLES_INET=y",
        "CONFIG_FUSE_FS=m",
        "CONFIG_ZRAM=m",
        "CONFIG_NTFS3_FS=m",
        "CONFIG_EXFAT_FS=m",
        "CONFIG_BTRFS_FS=m",
        "CONFIG_XFS_FS=m",
        "CONFIG_NLS_UTF8=m",
        "CONFIG_NLS_ISO8859_1=m",
        "CONFIG_TCG_TPM=y",
        "CONFIG_TCG_CRB=m",
        "CONFIG_TCG_TIS=m",
    ];
    match system {
        X8664Linux => config.extend(["CONFIG_KVM=m", "CONFIG_KVM_AMD=m"]),
        Aarch64Linux => config.push("CONFIG_KVM=y"),
        _ => {}
    }
    if flavour == VorpalOsFlavour::Desktop {
        config.extend([
            "CONFIG_SND_HDA_INTEL=m",
            "CONFIG_SND_HDA_GENERIC=m",
            "CONFIG_SND_HDA_CODEC_REALTEK=m",
            "CONFIG_SND_HDA_CODEC_HDMI=m",
            "CONFIG_SND_USB_AUDIO=m",
            "CONFIG_DRM_AMDGPU=m",
            "CONFIG_DRM_AMD_DC=y",
            "CONFIG_CFG80211=m",
            "CONFIG_MAC80211=m",
            "CONFIG_ATH12K=m",
            "CONFIG_WLAN_VENDOR_ATH=y",
            "CONFIG_BT=m",
            "CONFIG_BT_HCIBTUSB=m",
            "CONFIG_BT_RFCOMM=m",
            "CONFIG_BT_BNEP=m",
            "CONFIG_BT_HIDP=m",
            "CONFIG_UHID=m",
            "CONFIG_INPUT_UINPUT=m",
            "CONFIG_HIDRAW=y",
            "CONFIG_USB_HID=y",
            "CONFIG_HID_LOGITECH=m",
            "CONFIG_HID_LOGITECH_DJ=m",
            "CONFIG_HID_LOGITECH_HIDPP=m",
            "CONFIG_LEDS_CLASS=y",
            "CONFIG_LEDS_CLASS_MULTICOLOR=m",
            "CONFIG_SENSORS_NCT6775=m",
            "CONFIG_I2C_CHARDEV=m",
        ]);
        if system == X8664Linux {
            config.extend(["CONFIG_SENSORS_K10TEMP=m", "CONFIG_I2C_PIIX4=m"]);
        }
    }
    config
}

fn firmware_paths(flavour: VorpalOsFlavour) -> Vec<&'static str> {
    match flavour {
        VorpalOsFlavour::Builder | VorpalOsFlavour::Server => vec!["rtl_nic"],
        VorpalOsFlavour::Desktop => {
            vec!["rtl_nic", "amdgpu", "ath12k/WCN7850", "qca", "amd-ucode"]
        }
    }
}

fn collect_store_artifact_closure(
    roots: &[&str],
    mut get_dependencies: impl FnMut(&str) -> Option<Vec<String>>,
) -> Result<BTreeSet<String>> {
    fn visit<F>(
        digest: &str,
        artifacts: &mut BTreeSet<String>,
        get_dependencies: &mut F,
    ) -> Result<()>
    where
        F: FnMut(&str) -> Option<Vec<String>>,
    {
        if !artifacts.insert(digest.to_string()) {
            return Ok(());
        }
        let dependencies = get_dependencies(digest).ok_or_else(|| {
            anyhow::anyhow!(
                "store artifact dependency '{digest}' is not present in the config context"
            )
        })?;
        for dependency in dependencies {
            visit(&dependency, artifacts, get_dependencies)?;
        }
        Ok(())
    }

    let mut artifacts = BTreeSet::new();
    for root in roots {
        visit(root, &mut artifacts, &mut get_dependencies)?;
    }
    Ok(artifacts)
}

#[cfg(test)]
mod tests {
    use super::{
        firmware_paths, kernel_config, render_script, VorpalOsBuildPaths, VorpalOsFlavour,
    };
    use crate::api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux};
    use crate::artifact::script_utils::has_unexpanded_template_token;
    use std::{
        collections::BTreeSet,
        error::Error,
        io::Write,
        process::{Command, Stdio},
    };

    #[test]
    fn builder_has_no_extra_kernel_configuration() {
        assert_eq!(kernel_config(VorpalOsFlavour::Builder, X8664Linux).len(), 0);
        assert_eq!(
            kernel_config(VorpalOsFlavour::Builder, Aarch64Linux).len(),
            0
        );
    }

    #[test]
    fn server_options_are_a_subset_of_desktop_for_both_systems() {
        for system in [X8664Linux, Aarch64Linux] {
            let server = kernel_config(VorpalOsFlavour::Server, system)
                .into_iter()
                .collect::<BTreeSet<_>>();
            let desktop = kernel_config(VorpalOsFlavour::Desktop, system)
                .into_iter()
                .collect::<BTreeSet<_>>();
            assert!(server.is_subset(&desktop));
            assert!(desktop.difference(&server).next().is_some());
        }
    }

    #[test]
    fn architecture_specific_kernel_options_are_resolved() {
        let arm = kernel_config(VorpalOsFlavour::Desktop, Aarch64Linux);
        assert!(arm.contains(&"CONFIG_KVM=y"));
        assert!(!arm.contains(&"CONFIG_KVM_AMD=m"));
        assert!(!arm.contains(&"CONFIG_SENSORS_K10TEMP=m"));
        assert!(!arm.contains(&"CONFIG_I2C_PIIX4=m"));

        let x86 = kernel_config(VorpalOsFlavour::Desktop, X8664Linux);
        assert!(x86.contains(&"CONFIG_KVM=m"));
        assert!(x86.contains(&"CONFIG_KVM_AMD=m"));
        assert!(x86.contains(&"CONFIG_SENSORS_K10TEMP=m"));
        assert!(x86.contains(&"CONFIG_I2C_PIIX4=m"));
    }

    #[test]
    fn desktop_x86_kernel_options_match_the_current_iso_set() {
        let actual = kernel_config(VorpalOsFlavour::Desktop, X8664Linux)
            .into_iter()
            .collect::<BTreeSet<_>>();
        let expected = [
            "CONFIG_SND_HDA_INTEL=m",
            "CONFIG_SND_HDA_GENERIC=m",
            "CONFIG_SND_HDA_CODEC_REALTEK=m",
            "CONFIG_SND_HDA_CODEC_HDMI=m",
            "CONFIG_SND_USB_AUDIO=m",
            "CONFIG_DRM_AMDGPU=m",
            "CONFIG_DRM_AMD_DC=y",
            "CONFIG_CFG80211=m",
            "CONFIG_MAC80211=m",
            "CONFIG_ATH12K=m",
            "CONFIG_WLAN_VENDOR_ATH=y",
            "CONFIG_BT=m",
            "CONFIG_BT_HCIBTUSB=m",
            "CONFIG_BT_RFCOMM=m",
            "CONFIG_BT_BNEP=m",
            "CONFIG_BT_HIDP=m",
            "CONFIG_UHID=m",
            "CONFIG_KVM=m",
            "CONFIG_KVM_AMD=m",
            "CONFIG_VFIO=m",
            "CONFIG_VFIO_PCI=m",
            "CONFIG_VHOST_NET=m",
            "CONFIG_TUN=m",
            "CONFIG_VIRTUALIZATION=y",
            "CONFIG_MEMCG=y",
            "CONFIG_CGROUP_BPF=y",
            "CONFIG_BPF_SYSCALL=y",
            "CONFIG_CGROUP_DEVICE=y",
            "CONFIG_CGROUP_FREEZER=y",
            "CONFIG_CGROUP_SCHED=y",
            "CONFIG_BLK_CGROUP=y",
            "CONFIG_CPUSETS=y",
            "CONFIG_POSIX_MQUEUE=y",
            "CONFIG_VETH=m",
            "CONFIG_BRIDGE=m",
            "CONFIG_BRIDGE_NETFILTER=m",
            "CONFIG_MACVLAN=m",
            "CONFIG_IPVLAN=m",
            "CONFIG_VXLAN=m",
            "CONFIG_DUMMY=m",
            "CONFIG_WIREGUARD=m",
            "CONFIG_NF_TABLES=m",
            "CONFIG_NFT_NAT=m",
            "CONFIG_NFT_MASQ=m",
            "CONFIG_NFT_CT=m",
            "CONFIG_NF_NAT=m",
            "CONFIG_IP_NF_NAT=m",
            "CONFIG_IP_NF_TARGET_MASQUERADE=m",
            "CONFIG_NETFILTER_XT_MATCH_ADDRTYPE=m",
            "CONFIG_NETFILTER_XT_MATCH_CONNTRACK=m",
            "CONFIG_NETFILTER_XT_MARK=m",
            "CONFIG_NETFILTER_ADVANCED=y",
            "CONFIG_NF_TABLES_INET=y",
            "CONFIG_FUSE_FS=m",
            "CONFIG_INPUT_UINPUT=m",
            "CONFIG_HIDRAW=y",
            "CONFIG_USB_HID=y",
            "CONFIG_HID_LOGITECH=m",
            "CONFIG_HID_LOGITECH_DJ=m",
            "CONFIG_HID_LOGITECH_HIDPP=m",
            "CONFIG_LEDS_CLASS=y",
            "CONFIG_LEDS_CLASS_MULTICOLOR=m",
            "CONFIG_ZRAM=m",
            "CONFIG_NTFS3_FS=m",
            "CONFIG_EXFAT_FS=m",
            "CONFIG_BTRFS_FS=m",
            "CONFIG_XFS_FS=m",
            "CONFIG_NLS_UTF8=m",
            "CONFIG_NLS_ISO8859_1=m",
            "CONFIG_TCG_TPM=y",
            "CONFIG_TCG_CRB=m",
            "CONFIG_TCG_TIS=m",
            "CONFIG_SENSORS_K10TEMP=m",
            "CONFIG_SENSORS_NCT6775=m",
            "CONFIG_I2C_PIIX4=m",
            "CONFIG_I2C_CHARDEV=m",
        ]
        .into_iter()
        .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected);
    }

    #[test]
    fn firmware_paths_match_each_flavour() {
        assert_eq!(firmware_paths(VorpalOsFlavour::Builder), ["rtl_nic"]);
        assert_eq!(firmware_paths(VorpalOsFlavour::Server), ["rtl_nic"]);
        assert_eq!(
            firmware_paths(VorpalOsFlavour::Desktop),
            ["rtl_nic", "amdgpu", "ath12k/WCN7850", "qca", "amd-ucode"]
        );
    }

    #[test]
    fn desktop_script_parses_with_bash() -> Result<(), Box<dyn Error>> {
        for serial in ["ttyS0", "ttyAMA0"] {
            let paths = VorpalOsBuildPaths {
                linux_vorpal_slim: "/linux-vorpal-slim",
                kernel: "/kernel",
                kmod: "/kmod",
                rsync: "/rsync",
                systemd: "/systemd",
                firmware: "/firmware",
                overlays:
                    "/linux-pam /dbus /e2fsprogs /dosfstools /bubblewrap /login /libglvnd /mesa /nvidia",
                artifacts: "/vorpal /git",
                store_artifacts: "/protoc /rust-toolchain",
                store_prefix: "var/lib/vorpal/store/artifact/output/default",
                serial,
            };
            let script = render_script(&paths);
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
