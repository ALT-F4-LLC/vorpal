use crate::artifact::{libxcrypt::Libxcrypt, linux_pam::LinuxPam};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for util-linux login tools, installed as an FHS overlay.
#[derive(Default)]
pub struct UtilLinuxLogin<'a> {
    libxcrypt: Option<&'a str>,
    linux_pam: Option<&'a str>,
}

impl<'a> UtilLinuxLogin<'a> {
    /// Creates a builder for the util-linux login tools.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `libxcrypt` artifact.
    #[must_use]
    pub fn with_libxcrypt(mut self, libxcrypt: &'a str) -> Self {
        self.libxcrypt = Some(libxcrypt);
        self
    }

    /// Uses an existing Linux-PAM artifact.
    #[must_use]
    pub fn with_linux_pam(mut self, linux_pam: &'a str) -> Self {
        self.linux_pam = Some(linux_pam);
        self
    }

    /// Builds the util-linux login-tools overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source compilation, or artifact registration fails.
    #[expect(
        clippy::too_many_lines,
        reason = "configure, install, and runtime-only packaging are one build step"
    )]
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let libxcrypt = match self.libxcrypt {
            Some(digest) => digest.to_string(),
            None => Libxcrypt::new().build(context).await?,
        };
        let linux_pam = match self.linux_pam {
            Some(digest) => digest.to_string(),
            None => {
                LinuxPam::new()
                    .with_libxcrypt(&libxcrypt)
                    .build(context)
                    .await?
            }
        };

        let name = "util-linux-login";
        let source_name = "util-linux";
        let version = "2.41.1";
        let path = format!("https://sdk.vorpal.build/source/{source_name}-{version}.tar.xz");
        let source = ArtifactSource::new(source_name, &path).build();
        let libxcrypt_path = get_env_key(&libxcrypt);
        let linux_pam_path = get_env_key(&linux_pam);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\" \"$PWD/pkgconfig\"
            cp \"{linux_pam_path}/usr/lib/pkgconfig/\"pam*.pc \"$PWD/pkgconfig/\"
            sed -i \"s|^prefix=/usr$|prefix={linux_pam_path}/usr|\" \"$PWD/pkgconfig/\"pam*.pc
            export PKG_CONFIG_PATH=\"$PWD/pkgconfig:{libxcrypt_path}/lib/pkgconfig:/usr/lib/pkgconfig\"
            export CPPFLAGS=\"-I{linux_pam_path}/usr/include -I{libxcrypt_path}/include\"
            export CFLAGS=\"$CPPFLAGS\"
            export LDFLAGS=\"-L{linux_pam_path}/usr/lib -L{libxcrypt_path}/lib\"
            export LIBRARY_PATH=\"{linux_pam_path}/usr/lib:{libxcrypt_path}/lib\"
            export LD_LIBRARY_PATH=\"{linux_pam_path}/usr/lib:{libxcrypt_path}/lib\"
            pushd ./source/{source_name}/{source_name}-{version}
            ./configure \
                --prefix=/usr \
                --bindir=/usr/bin \
                --sbindir=/usr/sbin \
                --libdir=/usr/lib \
                --disable-all-programs \
                --enable-login \
                --enable-su \
                --enable-sulogin \
                --enable-runuser \
                --disable-nls \
                --disable-makeinstall-chown \
                --disable-makeinstall-setuid \
                --without-systemd \
                --without-python \
                --without-udev \
                --without-ncurses \
                --without-ncursesw \
                --without-tinfo \
                --without-readline
            make -j$(nproc)
            make DESTDIR=\"$VORPAL_OUTPUT\" install

            for directory in bin lib sbin; do
                if [ -d \"$VORPAL_OUTPUT/$directory\" ] && [ ! -L \"$VORPAL_OUTPUT/$directory\" ]; then
                    mkdir -p \"$VORPAL_OUTPUT/usr\"
                    mv \"$VORPAL_OUTPUT/$directory\" \"$VORPAL_OUTPUT/usr/$directory\"
                fi
            done
            for path in usr/bin/login usr/bin/su usr/sbin/sulogin usr/sbin/runuser; do
                test -x \"$VORPAL_OUTPUT/$path\"
            done

            mkdir -p \"$PWD/util-linux-login-libs\"
            : > \"$PWD/util-linux-login-libraries\"
            for executable in \
                \"$VORPAL_OUTPUT/usr/bin/login\" \
                \"$VORPAL_OUTPUT/usr/bin/su\" \
                \"$VORPAL_OUTPUT/usr/sbin/sulogin\" \
                \"$VORPAL_OUTPUT/usr/sbin/runuser\"; do
                readelf -d \"$executable\" |
                    sed -n 's/.*Shared library: \\[\\(.*\\)\\].*/\\1/p' \
                    >> \"$PWD/util-linux-login-libraries\"
            done
            sort -u \"$PWD/util-linux-login-libraries\" -o \"$PWD/util-linux-login-libraries\"
            while :; do
                before=$(wc -l < \"$PWD/util-linux-login-libraries\")
                while IFS= read -r library; do
                    for candidate in \
                        \"$VORPAL_OUTPUT/usr/lib/$library\" \
                        \"$VORPAL_OUTPUT/usr/lib/$library\".*; do
                        [ -e \"$candidate\" ] || [ -L \"$candidate\" ] || continue
                        cp -a \"$candidate\" \"$PWD/util-linux-login-libs/\"
                        if [ -f \"$candidate\" ] && [ ! -L \"$candidate\" ]; then
                            readelf -d \"$candidate\" |
                                sed -n 's/.*Shared library: \\[\\(.*\\)\\].*/\\1/p' \
                                >> \"$PWD/util-linux-login-libraries\"
                        fi
                    done
                done < \"$PWD/util-linux-login-libraries\"
                sort -u \"$PWD/util-linux-login-libraries\" -o \"$PWD/util-linux-login-libraries\"
                after=$(wc -l < \"$PWD/util-linux-login-libraries\")
                [ \"$after\" -eq \"$before\" ] && break
            done

            find \"$VORPAL_OUTPUT/usr/bin\" -mindepth 1 -maxdepth 1 \
                ! -name login ! -name su -exec rm -rf {{}} +
            find \"$VORPAL_OUTPUT/usr/sbin\" -mindepth 1 -maxdepth 1 \
                ! -name sulogin ! -name runuser -exec rm -rf {{}} +
            rm -rf \"$VORPAL_OUTPUT/usr/lib\" \"$VORPAL_OUTPUT/usr/share\" \
                \"$VORPAL_OUTPUT/usr/include\" \"$VORPAL_OUTPUT/etc\" \"$VORPAL_OUTPUT/var\"
            mkdir -p \"$VORPAL_OUTPUT/usr/lib\"
            cp -a \"$PWD/util-linux-login-libs/.\" \"$VORPAL_OUTPUT/usr/lib/\"

            for path in usr/bin/login usr/bin/su usr/sbin/sulogin usr/sbin/runuser; do
                test -x \"$VORPAL_OUTPUT/$path\"
            done
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected util-linux login overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
            linux_pam_path = linux_pam_path,
            libxcrypt_path = libxcrypt_path,
            source_name = source_name,
            version = version,
        };
        let steps = vec![step::shell(context, &[libxcrypt, linux_pam], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
