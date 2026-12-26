use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the pure-Python Jinja2 and `MarkupSafe` packages.
#[derive(Default)]
pub struct Jinja2;

impl Jinja2 {
    /// Creates a builder for Jinja2.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the pure-Python Jinja2 artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the sources or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "jinja2";
        let version = "3.1.6";
        let path = format!(
            "https://files.pythonhosted.org/packages/source/j/jinja2/{name}-{version}.tar.gz"
        );
        let markupsafe_path =
            "https://files.pythonhosted.org/packages/source/M/MarkupSafe/markupsafe-3.0.3.tar.gz";
        let source = ArtifactSource::new(name, &path).build();
        let markupsafe_source = ArtifactSource::new("markupsafe", markupsafe_path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/lib/python/site-packages\"
            cp -a ./source/{name}/{name}-{version}/src/jinja2 \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            cp -a ./source/markupsafe/markupsafe-3.0.3/src/markupsafe \"$VORPAL_OUTPUT/lib/python/site-packages/\"
            PYTHONPATH=\"$VORPAL_OUTPUT/lib/python/site-packages\" python3 -c 'import jinja2, markupsafe'",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source, markupsafe_source])
            .build(context)
            .await
    }
}
