use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{bzip2::Bzip2, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the `BusyBox` multi-call binary, built from source.
#[derive(Default)]
pub struct Busybox;

impl Busybox {
    /// Creates a builder for `BusyBox`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `BusyBox` artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "busybox";
        let version = "1.37.0";
        let path = format!("https://busybox.net/downloads/{name}-{version}.tar.bz2");
        let bzip2 = Bzip2::new().build(context).await?;
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/bin\"
            pushd ./source/{name}/{name}-{version}
            make defconfig
            sed -i \
                -e 's/^# CONFIG_STATIC is not set/CONFIG_STATIC=y/' \
                -e 's/^CONFIG_TC=y/# CONFIG_TC is not set/' \
                -e 's/^CONFIG_FEATURE_COMPRESS_USAGE=y/# CONFIG_FEATURE_COMPRESS_USAGE is not set/' \
                .config
            make oldconfig < /dev/null
            make -j$(nproc)
            cp busybox \"$VORPAL_OUTPUT/bin/busybox\"
            chmod +x \"$VORPAL_OUTPUT/bin/busybox\"",
        };
        let steps = vec![step::shell(context, &[bzip2], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
