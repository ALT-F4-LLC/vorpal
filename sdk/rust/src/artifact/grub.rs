use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{flex::Flex, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the GRUB bootloader, built from source.
#[derive(Default)]
pub struct Grub<'a> {
    flex: Option<&'a str>,
}

impl<'a> Grub<'a> {
    /// Creates a builder for GRUB.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing Flex artifact instead of building one.
    #[must_use]
    pub fn with_flex(mut self, flex: &'a str) -> Self {
        self.flex = Some(flex);
        self
    }

    /// Builds the GRUB artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if registering Flex, the source, or the artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let flex = match self.flex {
            Some(digest) => digest.to_string(),
            None => Flex::new().build(context).await?,
        };

        let name = "grub";
        let version = "2.12";
        let path = format!("https://mirrors.kernel.org/gnu/{name}/{name}-{version}.tar.xz");
        let source = ArtifactSource::new(name, &path).build();
        let common_options = "\
            --disable-werror \
            --disable-efiemu \
            --enable-grub-mkfont=no \
            --enable-grub-themes=no";

        let script = match context.get_system() {
            X8664Linux => {
                let script = formatdoc! {"
                    mkdir -p \"$VORPAL_OUTPUT\"
                    pushd ./source/{name}/{name}-{version}
                    echo depends bli part_gpt > grub-core/extra_deps.lst

                    mkdir -p build-pc
                    pushd build-pc
                    ../configure \
                        --prefix=\"$VORPAL_OUTPUT\" \
                        {common_options} \
                        --with-platform=pc \
                        --target=i386
                    make
                    make install
                    popd

                    mkdir -p build-efi
                    pushd build-efi
                    ../configure \
                        --prefix=\"$VORPAL_OUTPUT\" \
                        {common_options} \
                        --with-platform=efi \
                        --target=x86_64
                    make
                    make install",
                };
                script
            }
            Aarch64Linux => {
                let script = formatdoc! {"
                    mkdir -p \"$VORPAL_OUTPUT\"
                    pushd ./source/{name}/{name}-{version}
                    echo depends bli part_gpt > grub-core/extra_deps.lst
                    mkdir -p build-efi
                    pushd build-efi
                    ../configure \
                        --prefix=\"$VORPAL_OUTPUT\" \
                        {common_options} \
                        --with-platform=efi \
                        --target=arm64
                    make
                    make install",
                };
                script
            }
            _ => anyhow::bail!("unsupported system for {name} artifact"),
        };

        let steps = vec![step::shell(context, &[flex], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
