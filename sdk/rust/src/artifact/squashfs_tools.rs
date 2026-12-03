use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the `SquashFS` creation and extraction utilities.
#[derive(Default)]
pub struct SquashfsTools;

impl SquashfsTools {
    /// Creates a builder for `SquashFS` tools.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds `SquashFS` tools for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "squashfs-tools";
        let version = "4.7";
        let path = format!(
            "https://github.com/plougher/squashfs-tools/archive/refs/tags/{version}.tar.gz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/bin\"
            pushd ./source/{name}/{name}-{version}/squashfs-tools
            make XZ_SUPPORT=1 GZIP_SUPPORT=1 LZO_SUPPORT=0 LZ4_SUPPORT=0 ZSTD_SUPPORT=0 LZMA_XZ_SUPPORT=0
            cp mksquashfs unsquashfs \"$VORPAL_OUTPUT/bin/\"
            chmod +x \"$VORPAL_OUTPUT/bin/mksquashfs\" \"$VORPAL_OUTPUT/bin/unsquashfs\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
