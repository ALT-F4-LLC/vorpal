use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for FAT filesystem utilities, installed as an FHS overlay.
#[derive(Default)]
pub struct Dosfstools;

impl Dosfstools {
    /// Creates a builder for dosfstools.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the dosfstools overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if source compilation or artifact registration fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "dosfstools";
        let version = "4.2";
        let path = format!(
            "https://github.com/dosfstools/dosfstools/releases/download/v{version}/{name}-{version}.tar.gz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --prefix=/usr \
                --sbindir=/usr/sbin \
                --enable-compat-symlinks
            make -j$(nproc)
            make DESTDIR=\"$VORPAL_OUTPUT\" install

            for directory in bin lib sbin; do
                if [ -d \"$VORPAL_OUTPUT/$directory\" ] && [ ! -L \"$VORPAL_OUTPUT/$directory\" ]; then
                    mkdir -p \"$VORPAL_OUTPUT/usr\"
                    mv \"$VORPAL_OUTPUT/$directory\" \"$VORPAL_OUTPUT/usr/$directory\"
                fi
            done
            for path in usr/sbin/mkfs.fat usr/sbin/mkfs.vfat usr/sbin/fsck.vfat; do
                test -x \"$VORPAL_OUTPUT/$path\"
            done
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected dosfstools overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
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
