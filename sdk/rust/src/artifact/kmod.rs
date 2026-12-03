use crate::artifact::{cpython::Cpython, meson::Meson, ninja::Ninja, pkg_config::PkgConfig};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the Linux kernel module utilities.
#[derive(Default)]
pub struct Kmod<'a> {
    cpython: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
}

impl<'a> Kmod<'a> {
    /// Creates a builder for the kmod utilities.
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

    /// Uses an existing Meson artifact instead of building one.
    #[must_use]
    pub fn with_meson(mut self, meson: &'a str) -> Self {
        self.meson = Some(meson);
        self
    }

    /// Uses an existing Ninja artifact instead of building one.
    #[must_use]
    pub fn with_ninja(mut self, ninja: &'a str) -> Self {
        self.ninja = Some(ninja);
        self
    }

    /// Uses an existing `pkg-config` artifact instead of building one.
    #[must_use]
    pub fn with_pkg_config(mut self, pkg_config: &'a str) -> Self {
        self.pkg_config = Some(pkg_config);
        self
    }

    /// Builds kmod and its module-management commands.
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

        let name = "kmod";
        let version = "34.2";
        let path =
            format!("https://www.kernel.org/pub/linux/utils/kernel/kmod/{name}-{version}.tar.xz");
        let source = ArtifactSource::new(name, &path).build();
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let cpython_path = get_env_key(&cpython);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            export PATH=\"{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:{cpython_path}/bin:$PATH\"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=\"$VORPAL_OUTPUT\" \
                --sysconfdir=/etc \
                -Dzstd=disabled \
                -Dxz=disabled \
                -Dzlib=disabled \
                -Dopenssl=disabled \
                -Dmanpages=false \
                -Ddocs=false \
                -Dbuild-tests=false \
                -Dbashcompletiondir=no \
                -Dfishcompletiondir=no \
                -Dzshcompletiondir=no
            ninja -C build
            meson install -C build --no-rebuild --destdir \"$PWD/stage\"
            cp -a \"$PWD/stage$VORPAL_OUTPUT/.\" \"$VORPAL_OUTPUT/\"
            test -x \"$VORPAL_OUTPUT/bin/kmod\"
            for tool in depmod modprobe insmod rmmod lsmod modinfo; do
                test -e \"$VORPAL_OUTPUT/sbin/$tool\"
            done",
            meson_path = meson_path,
            ninja_path = ninja_path,
            pkg_config_path = pkg_config_path,
            cpython_path = cpython_path,
        };
        let steps = vec![
            step::shell(
                context,
                &[meson, ninja, pkg_config, cpython],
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
