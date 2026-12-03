use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for Gavin Howard's `bc`, built from source.
#[derive(Default)]
pub struct Bc;

impl Bc {
    /// Creates a builder for `bc`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `bc` artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "bc";
        let version = "7.0.3";
        let path = format!(
            "https://github.com/gavinhoward/bc/releases/download/{version}/bc-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/bc-{version}
            CC='gcc -std=c99' ./configure --prefix=\"$VORPAL_OUTPUT\" -G -O3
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
