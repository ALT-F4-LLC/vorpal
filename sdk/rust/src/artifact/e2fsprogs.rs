use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, pkg_config::PkgConfig, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the ext2/3/4 filesystem utilities, installed as an FHS overlay.
#[derive(Default)]
pub struct E2fsprogs;

impl E2fsprogs {
    /// Creates a builder for e2fsprogs.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Builds the e2fsprogs overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if source compilation or artifact registration fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let name = "e2fsprogs";
        let version = "1.47.3";
        let path = format!(
            "https://mirrors.edge.kernel.org/pub/linux/kernel/people/tytso/e2fsprogs/v{version}/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let pkg_config = PkgConfig::new().build(context).await?;
        let pkg_config_path = get_env_key(&pkg_config);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{pkg_config_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"/usr/lib/pkgconfig\"
            pushd ./source/{name}/{name}-{version}
            ./configure \
                --prefix=/usr \
                --sbindir=/usr/sbin \
                --sysconfdir=/etc \
                --disable-libblkid \
                --disable-libuuid \
                --disable-uuidd \
                --disable-fsck \
                --disable-nls \
                --disable-e2initrd-helper \
                --disable-fuse2fs \
                --without-udev-rules-dir \
                --without-crond-dir \
                --without-systemd-unit-dir
            make -j$(nproc)
            make DESTDIR=\"$VORPAL_OUTPUT\" install

            for directory in bin lib sbin; do
                if [ -d \"$VORPAL_OUTPUT/$directory\" ] && [ ! -L \"$VORPAL_OUTPUT/$directory\" ]; then
                    mkdir -p \"$VORPAL_OUTPUT/usr\"
                    mv \"$VORPAL_OUTPUT/$directory\" \"$VORPAL_OUTPUT/usr/$directory\"
                fi
            done
            rm -rf \"$VORPAL_OUTPUT/usr/share/info\" \"$VORPAL_OUTPUT/usr/share/man\"
            for path in usr/sbin/mkfs.ext4 usr/sbin/e2fsck usr/sbin/fsck.ext4; do
                test -x \"$VORPAL_OUTPUT/$path\"
            done
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected e2fsprogs overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
            name = name,
            pkg_config_path = pkg_config_path,
            version = version,
        };
        let steps = vec![step::shell(context, &[pkg_config], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
