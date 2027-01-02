use crate::artifact::{
    cpython::Cpython, elfutils::Elfutils, expat::Expat, flex::Flex, libdrm::Libdrm, libffi::Libffi,
    libglvnd::Libglvnd, llvm::Llvm, mako::Mako, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
    wayland::Wayland, wayland_protocols::WaylandProtocols,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

#[derive(Clone, Copy)]
struct MesaBuildPaths<'a> {
    cpython: &'a str,
    elfutils: &'a str,
    expat: &'a str,
    flex: &'a str,
    libdrm: &'a str,
    libffi: &'a str,
    libglvnd: &'a str,
    llvm: &'a str,
    mako: &'a str,
    meson: &'a str,
    ninja: &'a str,
    pkg_config: &'a str,
    wayland: &'a str,
    wayland_protocols: &'a str,
}

/// Artifact for Mesa GPU drivers (`virgl`, `llvmpipe`, and `radeonsi`, EGL/GLES2/GBM, Wayland)
/// packaged as an FHS overlay under `/usr/lib/opengl-driver` with `/run/opengl-driver` integration.
#[derive(Default)]
pub struct Mesa<'a> {
    cpython: Option<&'a str>,
    elfutils: Option<&'a str>,
    expat: Option<&'a str>,
    flex: Option<&'a str>,
    libdrm: Option<&'a str>,
    libffi: Option<&'a str>,
    libglvnd: Option<&'a str>,
    llvm: Option<&'a str>,
    mako: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
    wayland: Option<&'a str>,
    wayland_protocols: Option<&'a str>,
}

impl<'a> Mesa<'a> {
    /// Creates a builder for Mesa.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `CPython` artifact.
    #[must_use]
    pub fn with_cpython(mut self, digest: &'a str) -> Self {
        self.cpython = Some(digest);
        self
    }

    /// Uses an existing elfutils artifact.
    #[must_use]
    pub fn with_elfutils(mut self, digest: &'a str) -> Self {
        self.elfutils = Some(digest);
        self
    }

    /// Uses an existing Expat artifact.
    #[must_use]
    pub fn with_expat(mut self, digest: &'a str) -> Self {
        self.expat = Some(digest);
        self
    }

    /// Uses an existing Flex artifact.
    #[must_use]
    pub fn with_flex(mut self, digest: &'a str) -> Self {
        self.flex = Some(digest);
        self
    }

    /// Uses an existing `libdrm` artifact.
    #[must_use]
    pub fn with_libdrm(mut self, digest: &'a str) -> Self {
        self.libdrm = Some(digest);
        self
    }

    /// Uses an existing `libffi` artifact.
    #[must_use]
    pub fn with_libffi(mut self, digest: &'a str) -> Self {
        self.libffi = Some(digest);
        self
    }

    /// Uses an existing libglvnd artifact.
    #[must_use]
    pub fn with_libglvnd(mut self, digest: &'a str) -> Self {
        self.libglvnd = Some(digest);
        self
    }

    /// Uses an existing LLVM artifact.
    #[must_use]
    pub fn with_llvm(mut self, digest: &'a str) -> Self {
        self.llvm = Some(digest);
        self
    }

    /// Uses an existing Mako artifact.
    #[must_use]
    pub fn with_mako(mut self, digest: &'a str) -> Self {
        self.mako = Some(digest);
        self
    }

    /// Uses an existing Meson artifact.
    #[must_use]
    pub fn with_meson(mut self, digest: &'a str) -> Self {
        self.meson = Some(digest);
        self
    }

    /// Uses an existing Ninja artifact.
    #[must_use]
    pub fn with_ninja(mut self, digest: &'a str) -> Self {
        self.ninja = Some(digest);
        self
    }

    /// Uses an existing `pkg-config` artifact.
    #[must_use]
    pub fn with_pkg_config(mut self, digest: &'a str) -> Self {
        self.pkg_config = Some(digest);
        self
    }

    /// Uses an existing Wayland artifact.
    #[must_use]
    pub fn with_wayland(mut self, digest: &'a str) -> Self {
        self.wayland = Some(digest);
        self
    }

    /// Uses an existing `wayland-protocols` artifact.
    #[must_use]
    pub fn with_wayland_protocols(mut self, digest: &'a str) -> Self {
        self.wayland_protocols = Some(digest);
        self
    }

    /// Builds the Mesa FHS overlay artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source compilation, or artifact registration fails.
    #[expect(
        clippy::too_many_lines,
        reason = "Mesa configuration and opengl-driver overlay packaging form one build step"
    )]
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
        let libglvnd = match self.libglvnd {
            Some(digest) => digest.to_string(),
            None => {
                Libglvnd::new()
                    .with_cpython(&cpython)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .build(context)
                    .await?
            }
        };
        let flex = match self.flex {
            Some(digest) => digest.to_string(),
            None => Flex::new().build(context).await?,
        };
        let mako = match self.mako {
            Some(digest) => digest.to_string(),
            None => Mako::new().build(context).await?,
        };
        let expat = match self.expat {
            Some(digest) => digest.to_string(),
            None => Expat::new().build(context).await?,
        };
        let elfutils = match self.elfutils {
            Some(digest) => digest.to_string(),
            None => Elfutils::new().build(context).await?,
        };
        let libffi = match self.libffi {
            Some(digest) => digest.to_string(),
            None => Libffi::new().build(context).await?,
        };
        let libdrm = match self.libdrm {
            Some(digest) => digest.to_string(),
            None => {
                Libdrm::new()
                    .with_cpython(&cpython)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .build(context)
                    .await?
            }
        };
        let wayland = match self.wayland {
            Some(digest) => digest.to_string(),
            None => {
                Wayland::new()
                    .with_cpython(&cpython)
                    .with_expat(&expat)
                    .with_libffi(&libffi)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .build(context)
                    .await?
            }
        };
        let wayland_protocols = match self.wayland_protocols {
            Some(digest) => digest.to_string(),
            None => {
                WaylandProtocols::new()
                    .with_cpython(&cpython)
                    .with_expat(&expat)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .with_wayland(&wayland)
                    .build(context)
                    .await?
            }
        };
        let llvm = match self.llvm {
            Some(digest) => digest.to_string(),
            None => {
                Llvm::new()
                    .with_cpython(&cpython)
                    .with_ninja(&ninja)
                    .build(context)
                    .await?
            }
        };

        let name = "mesa";
        let version = "25.0.7";
        let path = format!("https://archive.mesa3d.org/{name}-{version}.tar.xz");
        let source = ArtifactSource::new(name, &path).build();

        let cpython_path = get_env_key(&cpython);
        let elfutils_path = get_env_key(&elfutils);
        let expat_path = get_env_key(&expat);
        let flex_path = get_env_key(&flex);
        let libdrm_path = get_env_key(&libdrm);
        let libffi_path = get_env_key(&libffi);
        let libglvnd_path = get_env_key(&libglvnd);
        let llvm_path = get_env_key(&llvm);
        let mako_path = get_env_key(&mako);
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let wayland_path = get_env_key(&wayland);
        let wayland_protocols_path = get_env_key(&wayland_protocols);

        let build_paths = MesaBuildPaths {
            cpython: &cpython_path,
            elfutils: &elfutils_path,
            expat: &expat_path,
            flex: &flex_path,
            libdrm: &libdrm_path,
            libffi: &libffi_path,
            libglvnd: &libglvnd_path,
            llvm: &llvm_path,
            mako: &mako_path,
            meson: &meson_path,
            ninja: &ninja_path,
            pkg_config: &pkg_config_path,
            wayland: &wayland_path,
            wayland_protocols: &wayland_protocols_path,
        };
        let script = render_script(&build_paths, name, version);

        let steps = vec![
            step::shell(
                context,
                &[
                    cpython,
                    elfutils,
                    expat,
                    flex,
                    libdrm,
                    libffi,
                    libglvnd,
                    llvm,
                    mako,
                    meson,
                    ninja,
                    pkg_config,
                    wayland,
                    wayland_protocols,
                ],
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

fn render_script(paths: &MesaBuildPaths<'_>, name: &str, version: &str) -> String {
    let MesaBuildPaths {
        cpython: cpython_path,
        elfutils: elfutils_path,
        expat: expat_path,
        flex: flex_path,
        libdrm: libdrm_path,
        libffi: libffi_path,
        libglvnd: libglvnd_path,
        llvm: llvm_path,
        mako: mako_path,
        meson: meson_path,
        ninja: ninja_path,
        pkg_config: pkg_config_path,
        wayland: wayland_path,
        wayland_protocols: wayland_protocols_path,
    } = *paths;

    formatdoc! {"
        mkdir -p \"$VORPAL_OUTPUT\"
        export PATH=\"{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:{flex_path}/bin:{cpython_path}/bin:{wayland_path}/bin:{llvm_path}/bin:$PATH\"
        export PKG_CONFIG_PATH=\"{expat_path}/lib/pkgconfig:{elfutils_path}/lib/pkgconfig:{libffi_path}/lib/pkgconfig:{libdrm_path}/lib/pkgconfig:{libglvnd_path}/usr/lib/opengl-driver/lib/pkgconfig:{wayland_path}/lib/pkgconfig:{wayland_protocols_path}/share/pkgconfig:/usr/lib/pkgconfig\"
        export PYTHONPATH=\"{mako_path}/lib/python/site-packages\"
        export CPPFLAGS=\"-I{expat_path}/include -I{elfutils_path}/include -I{libffi_path}/include -I{libdrm_path}/include -I{libglvnd_path}/usr/lib/opengl-driver/include -I{wayland_path}/include\"
        export CFLAGS=\"$CPPFLAGS\"
        export CXXFLAGS=\"$CPPFLAGS\"
        export LDFLAGS=\"-L{expat_path}/lib -L{elfutils_path}/lib -L{libffi_path}/lib -L{libdrm_path}/lib -L{libglvnd_path}/usr/lib/opengl-driver/lib -L{wayland_path}/lib -L{llvm_path}/lib -Wl,-rpath,/run/opengl-driver/lib:/usr/lib/opengl-driver/lib\"
        export LIBRARY_PATH=\"{expat_path}/lib:{elfutils_path}/lib:{libffi_path}/lib:{libdrm_path}/lib:{libglvnd_path}/usr/lib/opengl-driver/lib:{wayland_path}/lib:{llvm_path}/lib\"
        export LD_LIBRARY_PATH=\"{expat_path}/lib:{elfutils_path}/lib:{libffi_path}/lib:{libdrm_path}/lib:{libglvnd_path}/usr/lib/opengl-driver/lib:{wayland_path}/lib:{llvm_path}/lib\"

        pushd ./source/{name}/{name}-{version}
        meson setup build \
            --prefix=/usr/lib/opengl-driver \
            --libdir=lib \
            --buildtype=release \
            -Dplatforms=wayland \
            -Dgallium-drivers=virgl,llvmpipe,radeonsi \
            -Dvulkan-drivers= \
            -Dglx=disabled \
            -Degl=enabled \
            -Dgles1=disabled \
            -Dgles2=enabled \
            -Dgbm=enabled \
            -Dllvm=enabled \
            -Dshared-llvm=enabled \
            -Dglvnd=enabled \
            -Dzstd=disabled \
            -Dlibunwind=disabled \
            -Dlmsensors=disabled \
            -Dvalgrind=disabled \
            -Dvideo-codecs= \
            -Dshader-cache=enabled \
            -Dxmlconfig=enabled
        ninja -C build
        DESTDIR=\"$VORPAL_OUTPUT\" meson install -C build --no-rebuild

        DRIVER_LIB=\"$VORPAL_OUTPUT/usr/lib/opengl-driver/lib\"
        cp -a \"{libdrm_path}\"/lib/libdrm*.so* \"$DRIVER_LIB/\"
        cp -a \"{llvm_path}\"/lib/libLLVM*.so* \"$DRIVER_LIB/\"
        cp -a \"{wayland_path}\"/lib/libwayland-*.so* \"$DRIVER_LIB/\"
        cp -a \"{expat_path}\"/lib/libexpat.so* \"$DRIVER_LIB/\"
        cp -a \"{libffi_path}\"/lib/libffi.so* \"$DRIVER_LIB/\"
        cp -a \"{elfutils_path}\"/lib/libelf*.so* \"$DRIVER_LIB/\"

        mkdir -p \"$VORPAL_OUTPUT/etc/ld.so.conf.d\" \
            \"$VORPAL_OUTPUT/etc/tmpfiles.d\" \
            \"$VORPAL_OUTPUT/etc/environment.d\"
        cat > \"$VORPAL_OUTPUT/etc/ld.so.conf.d/opengl-driver.conf\" <<'EOF'
        /run/opengl-driver/lib
        /usr/lib/opengl-driver/lib
        EOF
        cat > \"$VORPAL_OUTPUT/etc/tmpfiles.d/opengl-driver.conf\" <<'EOF'
        L /run/opengl-driver - - - - /usr/lib/opengl-driver
        EOF
        cat > \"$VORPAL_OUTPUT/etc/environment.d/50-opengl.conf\" <<'EOF'
        LIBGL_DRIVERS_PATH=/run/opengl-driver/lib/dri
        GBM_BACKENDS_PATH=/run/opengl-driver/lib/gbm
        EOF

        test -e \"$DRIVER_LIB/libEGL_mesa.so.0\"
        test -e \"$VORPAL_OUTPUT/usr/lib/opengl-driver/share/glvnd/egl_vendor.d/50_mesa.json\"
        if [ -e \"$DRIVER_LIB/libEGL.so.1\" ] || [ -e \"$DRIVER_LIB/libGLESv2.so.2\" ]; then
            echo \"Mesa unexpectedly installed GLVND dispatch libraries\" >&2
            exit 1
        fi
        test -e \"$DRIVER_LIB/libgbm.so.1\"
        test -e \"$DRIVER_LIB/libdrm.so.2\"
        test -e \"$DRIVER_LIB/libgallium-{version}.so\"
        test -e \"$DRIVER_LIB/gbm/dri_gbm.so\""
    }
}

#[cfg(test)]
mod tests {
    use super::{render_script, MesaBuildPaths};
    use std::{
        error::Error,
        io::Write,
        process::{Command, Stdio},
    };

    #[test]
    fn generated_script_parses_with_sh() -> Result<(), Box<dyn Error>> {
        let paths = MesaBuildPaths {
            cpython: "/cpython",
            elfutils: "/elfutils",
            expat: "/expat",
            flex: "/flex",
            libdrm: "/libdrm",
            libffi: "/libffi",
            libglvnd: "/libglvnd",
            llvm: "/llvm",
            mako: "/mako",
            meson: "/meson",
            ninja: "/ninja",
            pkg_config: "/pkg-config",
            wayland: "/wayland",
            wayland_protocols: "/wayland-protocols",
        };
        let script = render_script(&paths, "mesa", "25.0.7");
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
