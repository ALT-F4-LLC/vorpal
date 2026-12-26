use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for GNU `gperf`, built from source.
#[derive(Default)]
pub struct Gperf;

impl Gperf {
    /// Creates a builder for GNU `gperf`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `gperf` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "gperf";
        let version = "3.3";
        let path = format!("https://mirrors.kernel.org/gnu/{name}/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure --prefix=\"$VORPAL_OUTPUT\"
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
