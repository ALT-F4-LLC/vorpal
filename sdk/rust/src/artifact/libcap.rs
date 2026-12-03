use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the Linux capabilities library.
#[derive(Default)]
pub struct Libcap;

impl Libcap {
    /// Creates a builder for `libcap`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the `libcap` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "libcap";
        let version = "2.76";
        let path = format!(
            "https://mirrors.edge.kernel.org/pub/linux/libs/security/linux-privs/libcap2/libcap-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/libcap-{version}
            make prefix=\"$VORPAL_OUTPUT\" lib=lib GOLANG=no PAM_CAP=no RAISE_SETFCAP=no install
            test -e \"$VORPAL_OUTPUT/lib/libcap.so\"
            test -e \"$VORPAL_OUTPUT/include/sys/capability.h\"
            test -e \"$VORPAL_OUTPUT/lib/pkgconfig/libcap.pc\"",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
