use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for GNU Flex, built from source.
#[derive(Default)]
pub struct Flex;

impl Flex {
    /// Creates a builder for GNU Flex.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the Flex artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "flex";
        let version = "2.6.4";
        let path = format!(
            "https://github.com/westes/flex/releases/download/v{version}/{name}-{version}.tar.gz"
        );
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
