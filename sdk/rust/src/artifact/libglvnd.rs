use crate::artifact::{cpython::Cpython, meson::Meson, ninja::Ninja, pkg_config::PkgConfig};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the GL Vendor-Neutral Dispatch libraries.
#[derive(Default)]
pub struct Libglvnd<'a> {
    cpython: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
}

impl<'a> Libglvnd<'a> {
    /// Creates a builder for libglvnd.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `CPython` artifact.
    #[must_use]
    pub fn with_cpython(mut self, cpython: &'a str) -> Self {
        self.cpython = Some(cpython);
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

    /// Uses an existing pkg-config artifact.
    #[must_use]
    pub fn with_pkg_config(mut self, pkg_config: &'a str) -> Self {
        self.pkg_config = Some(pkg_config);
        self
    }

    /// Builds the libglvnd FHS overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, or artifact fails.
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

        let name = "libglvnd";
        let version = "1.7.0";
        let path = format!(
            "https://gitlab.freedesktop.org/glvnd/libglvnd/-/archive/v{version}/libglvnd-v{version}.tar.gz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let cpython_path = get_env_key(&cpython);
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let script = render_script(
            version,
            &cpython_path,
            &meson_path,
            &ninja_path,
            &pkg_config_path,
        );
        let steps = vec![
            step::shell(
                context,
                &[cpython, meson, ninja, pkg_config],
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

fn render_script(
    version: &str,
    cpython_path: &str,
    meson_path: &str,
    ninja_path: &str,
    pkg_config_path: &str,
) -> String {
    formatdoc! {"
        mkdir -p \"$VORPAL_OUTPUT\"
        export PATH=\"{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:{cpython_path}/bin:$PATH\"
        export PKG_CONFIG_PATH=\"{pkg_config_path}/lib/pkgconfig\"

        pushd ./source/libglvnd/libglvnd-v{version}
        meson setup build \
            --prefix=/usr/lib/opengl-driver \
            --libdir=lib \
            -Dsysconfdir=/etc \
            -Dx11=disabled \
            -Dglx=disabled \
            -Degl=true \
            -Dgles1=false \
            -Dgles2=true \
            -Dheaders=true
        ninja -C build
        DESTDIR=\"$VORPAL_OUTPUT\" meson install -C build --no-rebuild

        DRIVER_LIB=\"$VORPAL_OUTPUT/usr/lib/opengl-driver/lib\"
        test -e \"$DRIVER_LIB/libEGL.so.1\"
        test -e \"$DRIVER_LIB/libGLESv2.so.2\"
        if ! grep -aFq \"/usr/lib/opengl-driver/share/glvnd/egl_vendor.d\" \"$DRIVER_LIB/libEGL.so.1\"; then
            echo \"libEGL does not contain the configured EGL vendor search path\" >&2
            exit 1
        fi"
    }
}

#[cfg(test)]
mod tests {
    use super::render_script;
    use std::{
        error::Error,
        io::Write,
        process::{Command, Stdio},
    };

    #[test]
    fn generated_script_parses_with_sh() -> Result<(), Box<dyn Error>> {
        let script = render_script("1.7.0", "/cpython", "/meson", "/ninja", "/pkg-config");
        let mut child = Command::new("sh").arg("-n").stdin(Stdio::piped()).spawn()?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| std::io::Error::other("missing shell stdin"))?;
        stdin.write_all(script.as_bytes())?;
        drop(stdin);
        assert!(child.wait()?.success());
        Ok(())
    }
}
