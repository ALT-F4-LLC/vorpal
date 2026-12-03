use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the Expat XML parser library.
#[derive(Default)]
pub struct Expat;

impl Expat {
    /// Creates a builder for Expat.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the Expat artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "expat";
        let version = "2.7.3";
        let path = format!(
            "https://github.com/libexpat/libexpat/releases/download/R_2_7_3/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --prefix=\"$VORPAL_OUTPUT\" \
                --disable-static \
                --without-docbook \
                --without-examples \
                --without-tests
            make
            make install
            test -f \"$VORPAL_OUTPUT/lib/pkgconfig/expat.pc\"
            test -e \"$VORPAL_OUTPUT/lib/libexpat.so.1\"",
            name = name,
            version = version,
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
