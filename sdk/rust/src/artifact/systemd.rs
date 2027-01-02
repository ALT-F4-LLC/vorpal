use crate::artifact::{
    cpython::Cpython, gperf::Gperf, jinja2::Jinja2, kmod::Kmod, libcap::Libcap,
    libxcrypt::Libxcrypt, linux_pam::LinuxPam, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for systemd with networking and resolver services.
#[derive(Default)]
pub struct Systemd<'a> {
    gperf: Option<&'a str>,
    jinja2: Option<&'a str>,
    kmod: Option<&'a str>,
    libcap: Option<&'a str>,
    libxcrypt: Option<&'a str>,
    linux_pam: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
    cpython: Option<&'a str>,
}

impl<'a> Systemd<'a> {
    /// Creates a builder for systemd.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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

    /// Uses an existing GNU `gperf` artifact.
    #[must_use]
    pub fn with_gperf(mut self, digest: &'a str) -> Self {
        self.gperf = Some(digest);
        self
    }

    /// Uses an existing `pkg-config` artifact.
    #[must_use]
    pub fn with_pkg_config(mut self, digest: &'a str) -> Self {
        self.pkg_config = Some(digest);
        self
    }

    /// Uses an existing `libcap` artifact.
    #[must_use]
    pub fn with_libcap(mut self, digest: &'a str) -> Self {
        self.libcap = Some(digest);
        self
    }

    /// Uses an existing `libxcrypt` artifact.
    #[must_use]
    pub fn with_libxcrypt(mut self, digest: &'a str) -> Self {
        self.libxcrypt = Some(digest);
        self
    }

    /// Uses an existing Linux-PAM overlay.
    #[must_use]
    pub fn with_linux_pam(mut self, digest: &'a str) -> Self {
        self.linux_pam = Some(digest);
        self
    }

    /// Uses an existing kmod artifact.
    #[must_use]
    pub fn with_kmod(mut self, digest: &'a str) -> Self {
        self.kmod = Some(digest);
        self
    }

    /// Uses an existing Jinja2 artifact.
    #[must_use]
    pub fn with_jinja2(mut self, digest: &'a str) -> Self {
        self.jinja2 = Some(digest);
        self
    }

    /// Uses an existing `CPython` artifact to run Meson.
    #[must_use]
    pub fn with_cpython(mut self, digest: &'a str) -> Self {
        self.cpython = Some(digest);
        self
    }

    /// Builds the systemd overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if dependencies, source compilation, or artifact registration fails.
    #[expect(
        clippy::too_many_lines,
        reason = "systemd configuration and overlay packaging form one build step"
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
        let gperf = match self.gperf {
            Some(digest) => digest.to_string(),
            None => Gperf::new().build(context).await?,
        };
        let pkg_config = match self.pkg_config {
            Some(digest) => digest.to_string(),
            None => PkgConfig::new().build(context).await?,
        };
        let libcap = match self.libcap {
            Some(digest) => digest.to_string(),
            None => Libcap::new().build(context).await?,
        };
        let libxcrypt = match self.libxcrypt {
            Some(digest) => digest.to_string(),
            None => Libxcrypt::new().build(context).await?,
        };
        let linux_pam = match self.linux_pam {
            Some(digest) => digest.to_string(),
            None => {
                LinuxPam::new()
                    .with_cpython(&cpython)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .with_libxcrypt(&libxcrypt)
                    .build(context)
                    .await?
            }
        };
        let kmod = match self.kmod {
            Some(digest) => digest.to_string(),
            None => {
                Kmod::new()
                    .with_cpython(&cpython)
                    .with_meson(&meson)
                    .with_ninja(&ninja)
                    .with_pkg_config(&pkg_config)
                    .build(context)
                    .await?
            }
        };
        let jinja2 = match self.jinja2 {
            Some(digest) => digest.to_string(),
            None => Jinja2::new().build(context).await?,
        };

        let name = "systemd";
        let version = "258.2";
        let path =
            format!("https://github.com/systemd/systemd/archive/refs/tags/v{version}.tar.gz");
        let source = ArtifactSource::new(name, &path).build();
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let gperf_path = get_env_key(&gperf);
        let pkg_config_path = get_env_key(&pkg_config);
        let libcap_path = get_env_key(&libcap);
        let kmod_path = get_env_key(&kmod);
        let libxcrypt_path = get_env_key(&libxcrypt);
        let linux_pam_path = get_env_key(&linux_pam);
        let jinja2_path = get_env_key(&jinja2);
        let cpython_path = get_env_key(&cpython);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\" \"$PWD/pkgconfig\"
            cp \"{linux_pam_path}/usr/lib/pkgconfig/\"pam*.pc \"$PWD/pkgconfig/\"
            sed -i \"s|^prefix=/usr$|prefix={linux_pam_path}/usr|\" \"$PWD/pkgconfig/\"pam*.pc
            export PATH=\"{meson_path}/bin:{ninja_path}/bin:{gperf_path}/bin:{pkg_config_path}/bin:{cpython_path}/bin:$PATH\"
            export PKG_CONFIG_PATH=\"$PWD/pkgconfig:{libcap_path}/lib/pkgconfig:{kmod_path}/lib/pkgconfig:{libxcrypt_path}/lib/pkgconfig:/usr/lib/pkgconfig\"
            export CPPFLAGS=\"-I{libcap_path}/include -I{kmod_path}/include -I{libxcrypt_path}/include -I{linux_pam_path}/usr/include\"
            export CFLAGS=\"$CPPFLAGS\"
            export LDFLAGS=\"-L{libcap_path}/lib -L{kmod_path}/lib -L{libxcrypt_path}/lib -L{linux_pam_path}/usr/lib\"
            export LIBRARY_PATH=\"{libcap_path}/lib:{kmod_path}/lib:{libxcrypt_path}/lib:{linux_pam_path}/usr/lib\"
            export LD_LIBRARY_PATH=\"{libcap_path}/lib:{kmod_path}/lib:{libxcrypt_path}/lib:{linux_pam_path}/usr/lib\"
            export PYTHONPATH=\"{jinja2_path}/lib/python/site-packages\"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=/usr \
                --sysconfdir=/etc \
                --localstatedir=/var \
                --buildtype=release \
                -Dmode=release \
                -Dauto_features=disabled \
                -Dlibmount=enabled \
                -Dblkid=enabled \
                -Dkmod=enabled \
                -Dopenssl=enabled \
                -Ddbus=disabled \
                -Dpam=enabled \
                -Dsplit-bin=true \
                -Dnetworkd=true \
                -Dresolve=true \
                -Dtimesyncd=true \
                -Dhwdb=true \
                -Dsysusers=true \
                -Dtmpfiles=true \
                -Dlogind=true \
                -Dhostnamed=false \
                -Dlocaled=false \
                -Dtimedated=false \
                -Dmachined=false \
                -Dportabled=false \
                -Dsysext=false \
                -Duserdb=false \
                -Dhomed=disabled \
                -Dfirstboot=false \
                -Dkernel-install=false \
                -Dbootloader=disabled \
                -Dukify=disabled \
                -Drepart=disabled \
                -Dvconsole=false \
                -Dnss-myhostname=false \
                -Dnss-systemd=false \
                -Dnss-resolve=disabled \
                -Dnss-mymachines=disabled \
                -Dman=disabled \
                -Dhtml=disabled \
                -Dtranslations=false \
                -Dtests=false \
                -Dinstall-tests=false \
                -Ddefault-dnssec=no \
                -Ddns-over-tls=false \
                -Dmount-path=/usr/bin/mount \
                -Dumount-path=/usr/bin/umount \
                -Dnologin-path=/usr/bin/false \
                -Dpamlibdir=/usr/lib/security \
                -Dpamconfdir=/usr/lib/pam.d
            ninja -C build
            DESTDIR=\"$VORPAL_OUTPUT\" meson install -C build --no-rebuild

            for directory in bin lib sbin; do
                if [ -d \"$VORPAL_OUTPUT/$directory\" ] && [ ! -L \"$VORPAL_OUTPUT/$directory\" ]; then
                    mkdir -p \"$VORPAL_OUTPUT/usr\"
                    mv \"$VORPAL_OUTPUT/$directory\" \"$VORPAL_OUTPUT/usr/$directory\"
                fi
            done
            mkdir -p \"$VORPAL_OUTPUT/usr/lib\" \"$VORPAL_OUTPUT/usr/bin\" \"$VORPAL_OUTPUT/usr/sbin\"
            cp -a \"{libxcrypt_path}\"/lib/libcrypt.so* \"$VORPAL_OUTPUT/usr/lib/\"
            cp -a \"{libcap_path}\"/lib/libcap.so* \"$VORPAL_OUTPUT/usr/lib/\"
            cp -a \"{kmod_path}\"/lib/libkmod.so* \"$VORPAL_OUTPUT/usr/lib/\"
            cp -a \"{kmod_path}/bin/kmod\" \"$VORPAL_OUTPUT/usr/bin/kmod\"
            for tool in modprobe depmod insmod rmmod lsmod modinfo; do
                ln -sfn ../bin/kmod \"$VORPAL_OUTPUT/usr/sbin/$tool\"
            done
            test -x \"$VORPAL_OUTPUT/usr/lib/systemd/systemd\"
            test -x \"$VORPAL_OUTPUT/usr/lib/systemd/systemd-logind\"
            test -e \"$VORPAL_OUTPUT/usr/lib/security/pam_systemd.so\"
            test -e \"$VORPAL_OUTPUT/usr/lib/pam.d/systemd-user\"
            for path in \"$VORPAL_OUTPUT\"/*; do
                [ -e \"$path\" ] || [ -L \"$path\" ] || continue
                case \"$(basename \"$path\")\" in
                    usr|etc|var) ;;
                    *) echo \"unexpected systemd overlay entry: $path\" >&2; exit 1 ;;
                esac
            done",
            meson_path = meson_path,
            ninja_path = ninja_path,
            gperf_path = gperf_path,
            pkg_config_path = pkg_config_path,
            libcap_path = libcap_path,
            kmod_path = kmod_path,
            libxcrypt_path = libxcrypt_path,
            linux_pam_path = linux_pam_path,
            jinja2_path = jinja2_path,
            cpython_path = cpython_path,
        };
        let steps = vec![
            step::shell(
                context,
                &[
                    meson, ninja, gperf, pkg_config, libcap, kmod, jinja2, cpython, libxcrypt,
                    linux_pam,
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
