use crate::artifact::cpython::Cpython;
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the Meson build system.
#[derive(Default)]
pub struct Meson<'a> {
    cpython: Option<&'a str>,
}

impl<'a> Meson<'a> {
    /// Creates a builder for Meson.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `CPython` artifact to run Meson.
    #[must_use]
    pub fn with_cpython(mut self, cpython: &'a str) -> Self {
        self.cpython = Some(cpython);
        self
    }

    /// Builds the Meson artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let cpython = match self.cpython {
            Some(digest) => digest.to_string(),
            None => Cpython::new().build(context).await?,
        };
        let name = "meson";
        let version = "1.9.1";
        let path = format!("https://github.com/mesonbuild/meson/releases/download/{version}/{name}-{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let cpython_path = get_env_key(&cpython);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/lib/meson\" \"$VORPAL_OUTPUT/bin\"
            export PATH=\"{cpython_path}/bin:$PATH\"
            pushd ./source/{name}/{name}-{version}
            cp -a . \"$VORPAL_OUTPUT/lib/meson/\"
            cat > \"$VORPAL_OUTPUT/bin/meson\" <<'EOF'
            #!/bin/sh
            exec python3 \"$(dirname \"$(readlink -f \"$0\")\")/../lib/meson/meson.py\" \"$@\"
            EOF
            chmod +x \"$VORPAL_OUTPUT/bin/meson\"
            \"$VORPAL_OUTPUT/bin/meson\" --version",
            cpython_path = cpython_path,
        };
        let steps = vec![step::shell(context, &[cpython], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
