use crate::artifact::vorpal::Vorpal;
use anyhow::Result;
use vorpal_sdk::{
    artifact::{
        git::Git, linux_vorpal::LinuxVorpal, protoc::Protoc, rust_toolchain::RustToolchain,
        vorpal_os::VorpalOs, vorpal_os::VorpalOsFlavour,
    },
    context::ConfigContext,
};

/// Builds the Builder Vorpal OS root filesystem.
pub struct VorpalOsImage {
    flavour: VorpalOsFlavour,
}

impl VorpalOsImage {
    /// Creates a Builder root filesystem.
    #[must_use]
    pub fn new(flavour: VorpalOsFlavour) -> Self {
        Self { flavour }
    }

    /// Builds the operating-system artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if a config-owned artifact or OS fails to build.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let linux_vorpal = LinuxVorpal::new().build(context).await?;
        let rust_toolchain = RustToolchain::new().build(context).await?;
        let protoc = Protoc::new().build(context).await?;
        let vorpal = Vorpal::new().build(context).await?;
        let git = Git::new().build(context).await?;
        let suffix = match self.flavour {
            VorpalOsFlavour::Builder => "builder",
        };
        let os_name = format!("vorpal-os-{suffix}");
        let os_alias = format!("{os_name}:latest");
        let os = VorpalOs::new(&os_name, self.flavour)
            .with_aliases(vec![&os_alias])
            .with_artifacts(vec![&vorpal, &git])
            .with_store_artifacts(vec![&linux_vorpal, &rust_toolchain, &protoc])
            .build(context)
            .await?;

        Ok(os)
    }
}
