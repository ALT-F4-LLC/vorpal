use crate::artifact::vorpal::Vorpal;
use anyhow::Result;
use vorpal_sdk::{
    artifact::{
        git::Git, iso_image::IsoImage, linux_vorpal::LinuxVorpal, protoc::Protoc,
        rust_toolchain::RustToolchain, vorpal_os::VorpalOs, vorpal_os::VorpalOsFlavour,
    },
    context::ConfigContext,
};

/// Builds a Builder or Server Vorpal OS root filesystem and optionally its ISO.
pub struct VorpalOsImage {
    flavour: VorpalOsFlavour,
    iso: bool,
}

impl VorpalOsImage {
    /// Creates a Builder or Server root filesystem with optional ISO packaging.
    #[must_use]
    pub fn new(flavour: VorpalOsFlavour, iso: bool) -> Self {
        Self { flavour, iso }
    }

    /// Builds the operating-system artifact and optionally its ISO.
    ///
    /// # Errors
    ///
    /// Returns an error if a config-owned artifact, OS, or ISO fails to build.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let linux_vorpal = LinuxVorpal::new().build(context).await?;
        let rust_toolchain = RustToolchain::new().build(context).await?;
        let protoc = Protoc::new().build(context).await?;
        let vorpal = Vorpal::new().build(context).await?;
        let git = Git::new().build(context).await?;
        let suffix = match self.flavour {
            VorpalOsFlavour::Builder => "builder",
            VorpalOsFlavour::Server => "server",
        };
        let os_name = format!("vorpal-os-{suffix}");
        let os_alias = format!("{os_name}:latest");
        let os = VorpalOs::new(&os_name, self.flavour)
            .with_aliases(vec![&os_alias])
            .with_artifacts(vec![&vorpal, &git])
            .with_store_artifacts(vec![&linux_vorpal, &rust_toolchain, &protoc])
            .build(context)
            .await?;

        if self.iso {
            let iso_name = format!("vorpal-iso-{suffix}");
            let iso_alias = format!("{iso_name}:latest");
            IsoImage::new(&iso_name, &os)
                .with_aliases(vec![&iso_alias])
                .build(context)
                .await
        } else {
            Ok(os)
        }
    }
}
