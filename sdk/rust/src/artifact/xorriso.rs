use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for GNU xorriso, built from source.
#[derive(Default)]
pub struct Xorriso;

impl Xorriso {
    /// Creates a builder for GNU xorriso.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the xorriso artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "xorriso";
        let version = "1.5.6.pl02";
        let path = format!("https://mirrors.kernel.org/gnu/xorriso/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/xorriso-1.5.6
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
