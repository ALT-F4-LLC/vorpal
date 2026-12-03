use crate::artifact::{
    cpython::Cpython, expat::Expat, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
    wayland::Wayland,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for `wayland-protocols` XML protocol definitions.
#[derive(Default)]
pub struct WaylandProtocols<'a> {
    cpython: Option<&'a str>,
    expat: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
    wayland: Option<&'a str>,
}

impl<'a> WaylandProtocols<'a> {
    /// Creates a builder for `wayland-protocols`.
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

    /// Uses an existing Wayland artifact.
    #[must_use]
    pub fn with_wayland(mut self, wayland: &'a str) -> Self {
        self.wayland = Some(wayland);
        self
    }

    /// Builds the `wayland-protocols` artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, or artifact fails to build.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let cpython = match self.cpython {
            Some(digest) => digest.to_string(),
            None => Cpython::new().build(context).await?,
        };
        let expat = match self.expat {
            Some(digest) => digest.to_string(),
            None => Expat::new().build(context).await?,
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
        let wayland = match self.wayland {
            Some(digest) => digest.to_string(),
            None => {
                Wayland::new()
                    .with_cpython(&cpython)
                    .with_expat(&expat)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .build(context)
                    .await?
            }
        };

        let name = "wayland-protocols";
        let version = "1.45";
        let path = format!(
            "https://gitlab.freedesktop.org/wayland/wayland-protocols/-/releases/{version}/downloads/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let cpython_path = get_env_key(&cpython);
        let expat_path = get_env_key(&expat);
        let wayland_path = get_env_key(&wayland);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:{cpython_path}/bin:{wayland_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"{wayland_path}/lib/pkgconfig\"
            export LD_LIBRARY_PATH=\"{expat_path}/lib:{wayland_path}/lib\"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=\"$VORPAL_OUTPUT\" \
                --buildtype=release \
                -Dtests=false
            ninja -C build
            meson install -C build --no-rebuild
            test -f \"$VORPAL_OUTPUT/share/pkgconfig/wayland-protocols.pc\"",
        };
        let steps = vec![
            step::shell(
                context,
                &[meson, ninja, pkg_config, cpython, expat, wayland],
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
