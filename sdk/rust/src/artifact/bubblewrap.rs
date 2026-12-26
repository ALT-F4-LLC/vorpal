use crate::artifact::{
    cpython::Cpython, libcap::Libcap, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for Bubblewrap, installed as an FHS overlay.
#[derive(Default)]
pub struct Bubblewrap<'a> {
    cpython: Option<&'a str>,
    libcap: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
}

impl<'a> Bubblewrap<'a> {
    /// Creates a builder for Bubblewrap.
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

    /// Uses an existing Linux capabilities artifact.
    #[must_use]
    pub fn with_libcap(mut self, libcap: &'a str) -> Self {
        self.libcap = Some(libcap);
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

    /// Builds the Bubblewrap overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source compilation, or artifact registration fails.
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
        let libcap = match self.libcap {
            Some(digest) => digest.to_string(),
            None => Libcap::new().build(context).await?,
        };

        let name = "bubblewrap";
        let version = "0.11.0";
        let path = format!(
            "https://github.com/containers/bubblewrap/releases/download/v{version}/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let cpython_path = get_env_key(&cpython);
        let libcap_path = get_env_key(&libcap);
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{cpython_path}/bin:{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"{libcap_path}/lib/pkgconfig:/usr/lib/pkgconfig\"
            export CPPFLAGS=\"-I{libcap_path}/include\"
            export CFLAGS=\"$CPPFLAGS\"
            export LDFLAGS=\"-L{libcap_path}/lib\"
            export LIBRARY_PATH=\"{libcap_path}/lib\"
            export LD_LIBRARY_PATH=\"{libcap_path}/lib\"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=/usr \
                --buildtype=release \
                -Dselinux=disabled \
                -Dman=disabled \
                -Dtests=false \
                -Dbash_completion=disabled \
                -Dzsh_completion=disabled
            ninja -C build
            DESTDIR=\"$VORPAL_OUTPUT\" meson install -C build --no-rebuild

            mkdir -p \"$VORPAL_OUTPUT/usr/lib\"
            cp -a \"{libcap_path}\"/lib/libcap.so* \"$VORPAL_OUTPUT/usr/lib/\"
            test -x \"$VORPAL_OUTPUT/usr/bin/bwrap\"
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected Bubblewrap overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
            cpython_path = cpython_path,
            libcap_path = libcap_path,
            meson_path = meson_path,
            ninja_path = ninja_path,
            pkg_config_path = pkg_config_path,
            name = name,
            version = version,
        };
        let steps = vec![
            step::shell(
                context,
                &[cpython, libcap, meson, ninja, pkg_config],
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
