use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the `libffi` foreign function interface library.
#[derive(Default)]
pub struct Libffi;

impl Libffi {
    /// Creates a builder for `libffi`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `libffi` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "libffi";
        let version = "3.4.8";
        let path = format!(
            "https://github.com/libffi/libffi/releases/download/v{version}/{name}-{version}.tar.gz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --prefix=\"$VORPAL_OUTPUT\" \
                --libdir=\"$VORPAL_OUTPUT/lib\" \
                --disable-static \
                --disable-docs
            make -j$(nproc)
            make install
            test -f \"$VORPAL_OUTPUT/lib/pkgconfig/libffi.pc\"
            test -e \"$VORPAL_OUTPUT/lib/libffi.so.8\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
