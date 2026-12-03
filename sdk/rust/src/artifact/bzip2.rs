use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the `bzip2` compressor, built from source.
#[derive(Default)]
pub struct Bzip2;

impl Bzip2 {
    /// Creates a builder for `bzip2`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `bzip2` artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "bzip2";
        let version = "1.0.8";
        let path = format!("https://sourceware.org/pub/{name}/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            make
            make install PREFIX=\"$VORPAL_OUTPUT\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
