use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the Ninja build system.
#[derive(Default)]
pub struct Ninja;

impl Ninja {
    /// Creates a builder for Ninja.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the Ninja artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "ninja";
        let version = "1.13.1";
        let path =
            format!("https://github.com/ninja-build/ninja/archive/refs/tags/v{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/bin\"
            pushd ./source/{name}/{name}-{version}
            python3 configure.py --bootstrap
            cp ninja \"$VORPAL_OUTPUT/bin/ninja\"
            chmod +x \"$VORPAL_OUTPUT/bin/ninja\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
