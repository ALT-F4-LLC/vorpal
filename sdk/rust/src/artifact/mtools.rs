use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for GNU mtools, built from source.
#[derive(Default)]
pub struct Mtools;

impl Mtools {
    /// Creates a builder for GNU mtools.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the mtools artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "mtools";
        let version = "4.0.49";
        let path = format!("https://mirrors.kernel.org/gnu/{name}/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure --prefix=\"$VORPAL_OUTPUT\" --without-x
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
