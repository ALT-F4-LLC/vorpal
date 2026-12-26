use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the `libxcrypt` password hashing library.
#[derive(Default)]
pub struct Libxcrypt;

impl Libxcrypt {
    /// Creates a builder for `libxcrypt`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `libxcrypt` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "libxcrypt";
        let version = "4.4.38";
        let path = format!(
            "https://github.com/besser82/{name}/releases/download/v{version}/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --prefix=\"$VORPAL_OUTPUT\" \
                --disable-static \
                --enable-hashes=strong,glibc \
                --enable-obsolete-api=no \
                --disable-failure-tokens
            make
            make install
            test -f \"$VORPAL_OUTPUT/include/crypt.h\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
