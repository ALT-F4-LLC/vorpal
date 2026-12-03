use crate::artifact::{
    cpython::Cpython, expat::Expat, libffi::Libffi, meson::Meson, ninja::Ninja,
    pkg_config::PkgConfig,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for Wayland core libraries (`libwayland-client`, `libwayland-server`, `wayland-scanner`).
#[derive(Default)]
pub struct Wayland<'a> {
    cpython: Option<&'a str>,
    expat: Option<&'a str>,
    libffi: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
}

impl<'a> Wayland<'a> {
    /// Creates a builder for Wayland.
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

    /// Uses an existing Expat artifact.
    #[must_use]
    pub fn with_expat(mut self, expat: &'a str) -> Self {
        self.expat = Some(expat);
        self
    }

    /// Uses an existing `libffi` artifact.
    #[must_use]
    pub fn with_libffi(mut self, libffi: &'a str) -> Self {
        self.libffi = Some(libffi);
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

    /// Builds the Wayland artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, or artifact fails to build.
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
        let expat = match self.expat {
            Some(digest) => digest.to_string(),
            None => Expat::new().build(context).await?,
        };
        let libffi = match self.libffi {
            Some(digest) => digest.to_string(),
            None => Libffi::new().build(context).await?,
        };

        let name = "wayland";
        let version = "1.24.0";
        let path = format!(
            "https://gitlab.freedesktop.org/wayland/wayland/-/releases/{version}/downloads/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let cpython_path = get_env_key(&cpython);
        let expat_path = get_env_key(&expat);
        let libffi_path = get_env_key(&libffi);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:{cpython_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"{expat_path}/lib/pkgconfig:{libffi_path}/lib/pkgconfig\"
            export LD_LIBRARY_PATH=\"{expat_path}/lib:{libffi_path}/lib\"
            export LDFLAGS=\"-Wl,-rpath,{expat_path}/lib -Wl,-rpath,{libffi_path}/lib\"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=\"$VORPAL_OUTPUT\" \
                --libdir=lib \
                --buildtype=release \
                -Ddocumentation=false \
                -Dtests=false \
                -Ddtd_validation=false
            ninja -C build
            meson install -C build --no-rebuild
            test -x \"$VORPAL_OUTPUT/bin/wayland-scanner\"
            test -e \"$VORPAL_OUTPUT/lib/libwayland-client.so.0\"
            test -e \"$VORPAL_OUTPUT/lib/libwayland-server.so.0\"",
        };
        let steps = vec![
            step::shell(
                context,
                &[meson, ninja, pkg_config, cpython, expat, libffi],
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
