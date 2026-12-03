use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{pkg_config::PkgConfig, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for elfutils' `libelf` library, built from source.
#[derive(Default)]
pub struct Elfutils<'a> {
    pkg_config: Option<&'a str>,
}

impl<'a> Elfutils<'a> {
    /// Creates a builder for elfutils.
    #[must_use]
    pub fn new() -> Self {
        Self { pkg_config: None }
    }

    /// Uses an existing `pkg-config` artifact instead of building one.
    #[must_use]
    pub fn with_pkg_config(mut self, pkg_config: &'a str) -> Self {
        self.pkg_config = Some(pkg_config);
        self
    }

    /// Builds the elfutils `libelf` artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering the source or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let pkg_config = match self.pkg_config {
            Some(digest) => digest.to_string(),
            None => PkgConfig::new().build(context).await?,
        };
        let name = "elfutils";
        let version = "0.193";
        let path =
            format!("https://sourceware.org/elfutils/ftp/{version}/{name}-{version}.tar.bz2");
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/lib/pkgconfig\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --without-bzlib \
                --without-zstd \
                --prefix=\"$VORPAL_OUTPUT\" \
                --disable-debuginfod \
                --enable-libdebuginfod=dummy
            make
            make -C libelf install
            cp config/libelf.pc \"$VORPAL_OUTPUT/lib/pkgconfig/libelf.pc\"",
        };
        let steps = vec![step::shell(context, &[pkg_config], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
