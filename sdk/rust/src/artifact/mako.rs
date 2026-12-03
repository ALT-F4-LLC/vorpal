use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the pure-Python `Mako`, `MarkupSafe`, `PyYAML`, and `packaging` packages used by Mesa.
#[derive(Default)]
pub struct Mako;

impl Mako {
    /// Creates a builder for `Mako`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the pure-Python `Mako` + `MarkupSafe` + `PyYAML` + `packaging` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the sources or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "mako";
        let version = "1.3.10";
        let path = format!(
            "https://files.pythonhosted.org/packages/source/M/Mako/{name}-{version}.tar.gz"
        );
        let markupsafe_path =
            "https://files.pythonhosted.org/packages/source/M/MarkupSafe/markupsafe-3.0.3.tar.gz";
        let pyyaml_path =
            "https://files.pythonhosted.org/packages/source/p/pyyaml/pyyaml-6.0.2.tar.gz";
        let packaging_path =
            "https://files.pythonhosted.org/packages/source/p/packaging/packaging-24.2.tar.gz";
        let source = ArtifactSource::new(name, &path).build();
        let markupsafe_source = ArtifactSource::new("markupsafe", markupsafe_path).build();
        let pyyaml_source = ArtifactSource::new("pyyaml", pyyaml_path).build();
        let packaging_source = ArtifactSource::new("packaging", packaging_path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/lib/python/site-packages\"
            cp -a ./source/{name}/{name}-{version}/mako \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            cp -a ./source/markupsafe/markupsafe-3.0.3/src/markupsafe \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            cp -a ./source/pyyaml/pyyaml-6.0.2/lib/yaml \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            cp -a ./source/packaging/packaging-24.2/src/packaging \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            PYTHONPATH=\"$VORPAL_OUTPUT/lib/python/site-packages\" python3 -c 'import mako, markupsafe, yaml, packaging'",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![
                source,
                markupsafe_source,
                pyyaml_source,
                packaging_source,
            ])
            .build(context)
            .await
    }
}
