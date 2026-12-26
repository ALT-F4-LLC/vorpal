use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for `pkg-config`, built from source.
#[derive(Default)]
pub struct PkgConfig;

impl PkgConfig {
    /// Creates a builder for `pkg-config`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `pkg-config` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "pkg-config";
        let version = "0.29.2";
        let path = format!("https://pkgconfig.freedesktop.org/releases/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            CFLAGS=\"-std=gnu89 -Wno-error=int-conversion\" ./configure \
                --prefix=\"$VORPAL_OUTPUT\" \
                --with-internal-glib
            make
            make install",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
