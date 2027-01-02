use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::{bail, Result};
use indoc::formatdoc;

/// Artifact for the `CMake` build system.
#[derive(Default)]
pub struct Cmake;

impl Cmake {
    /// Creates a builder for `CMake`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `CMake` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if the target system is unsupported or artifact registration fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "cmake";
        let version = "4.0.3";
        let source_arch = match context.get_system() {
            Aarch64Linux => "linux-aarch64",
            X8664Linux => "linux-x86_64",
            _ => bail!("unsupported system for cmake artifact"),
        };
        let path = format!(
            "https://github.com/Kitware/CMake/releases/download/v{version}/{name}-{version}-{source_arch}.tar.gz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/bin\"
            cp -a ./source/{name}/{name}-{version}-{source_arch}/bin/* \"$VORPAL_OUTPUT/bin/\"
            cp -a ./source/{name}/{name}-{version}-{source_arch}/share \"$VORPAL_OUTPUT/share\"
            test -x \"$VORPAL_OUTPUT/bin/cmake\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
