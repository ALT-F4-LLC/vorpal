use crate::artifact::{
    cpython::Cpython, libxcrypt::Libxcrypt, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for Linux-PAM, installed as an FHS overlay.
#[derive(Default)]
pub struct LinuxPam<'a> {
    cpython: Option<&'a str>,
    libxcrypt: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
}

impl<'a> LinuxPam<'a> {
    /// Creates a builder for Linux-PAM.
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

    /// Uses an existing `libxcrypt` artifact.
    #[must_use]
    pub fn with_libxcrypt(mut self, libxcrypt: &'a str) -> Self {
        self.libxcrypt = Some(libxcrypt);
        self
    }

    /// Uses an existing Meson artifact.
    #[must_use]
    pub fn with_meson(mut self, meson: &'a str) -> Self {
        self.meson = Some(meson);
        self
    }

    /// Uses an existing Ninja artifact.
    #[must_use]
    pub fn with_ninja(mut self, ninja: &'a str) -> Self {
        self.ninja = Some(ninja);
        self
    }

    /// Uses an existing `pkg-config` artifact.
    #[must_use]
    pub fn with_pkg_config(mut self, pkg_config: &'a str) -> Self {
        self.pkg_config = Some(pkg_config);
        self
    }

    /// Builds the Linux-PAM overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source compilation, or artifact
    /// registration fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let cpython = match self.cpython {
            Some(digest) => digest.to_string(),
            None => Cpython::new().build(context).await?,
        };
        let meson = match self.meson {
            Some(digest) => digest.to_string(),
            None => Meson::new().with_cpython(&cpython).build(context).await?,
        };
        let ninja = match self.ninja {
            Some(digest) => digest.to_string(),
            None => Ninja::new().build(context).await?,
        };
        let pkg_config = match self.pkg_config {
            Some(digest) => digest.to_string(),
            None => PkgConfig::new().build(context).await?,
        };
        let libxcrypt = match self.libxcrypt {
            Some(digest) => digest.to_string(),
            None => Libxcrypt::new().build(context).await?,
        };

        let name = "linux-pam";
        let version = "1.7.1";
        let path = format!(
            "https://github.com/linux-pam/linux-pam/releases/download/v{version}/Linux-PAM-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let cpython_path = get_env_key(&cpython);
        let libxcrypt_path = get_env_key(&libxcrypt);
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{cpython_path}/bin:{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"{libxcrypt_path}/lib/pkgconfig\"
            export CPPFLAGS=\"-I{libxcrypt_path}/include\"
            export CFLAGS=\"$CPPFLAGS\"
            export LDFLAGS=\"-L{libxcrypt_path}/lib\"
            export LIBRARY_PATH=\"{libxcrypt_path}/lib\"
            export LD_LIBRARY_PATH=\"{libxcrypt_path}/lib\"
            pushd ./source/{name}/Linux-PAM-{version}
            meson setup build \
                --prefix=/usr \
                --sysconfdir=/etc \
                --libdir=lib \
                --buildtype=release \
                -Ddocs=disabled \
                -Di18n=disabled \
                -Daudit=disabled \
                -Deconf=disabled \
                -Dlogind=disabled \
                -Delogind=disabled \
                -Dselinux=disabled \
                -Dnis=disabled \
                -Dopenssl=disabled \
                -Dpam_userdb=disabled \
                -Dpam_lastlog=disabled \
                -Dexamples=false \
                -Dxtests=false \
                -Dvendordir=/usr/lib/pam.d \
                -Dsecuredir=/usr/lib/security
            ninja -C build
            DESTDIR=\"$VORPAL_OUTPUT\" meson install -C build --no-rebuild

            for directory in bin lib sbin; do
                if [ -d \"$VORPAL_OUTPUT/$directory\" ] && [ ! -L \"$VORPAL_OUTPUT/$directory\" ]; then
                    mkdir -p \"$VORPAL_OUTPUT/usr\"
                    mv \"$VORPAL_OUTPUT/$directory\" \"$VORPAL_OUTPUT/usr/$directory\"
                fi
            done
            mkdir -p \"$VORPAL_OUTPUT/usr/lib\"
            cp -a \"{libxcrypt_path}\"/lib/libcrypt.so* \"$VORPAL_OUTPUT/usr/lib/\"
            for path in \
                usr/lib/libpam.so.0 \
                usr/lib/security/pam_unix.so \
                usr/lib/security/pam_loginuid.so \
                usr/lib/security/pam_keyinit.so \
                usr/lib/security/pam_namespace.so \
                usr/lib/security/pam_umask.so \
                usr/lib/pkgconfig/pam.pc; do
                test -e \"$VORPAL_OUTPUT/$path\"
            done
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected Linux-PAM overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
            name = name,
            version = version,
            cpython_path = cpython_path,
            libxcrypt_path = libxcrypt_path,
            meson_path = meson_path,
            ninja_path = ninja_path,
            pkg_config_path = pkg_config_path,
        };
        let steps = vec![
            step::shell(
                context,
                &[meson, ninja, pkg_config, cpython, libxcrypt],
                &[],
                script,
                &[],
            )
            .await?,
        ];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}
