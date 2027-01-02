use crate::artifact::{
    cpython::Cpython, expat::Expat, meson::Meson, ninja::Ninja, pkg_config::PkgConfig,
    systemd::Systemd,
};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for the D-Bus message bus broker and its runtime files.
#[derive(Default)]
pub struct DbusBroker<'a> {
    cpython: Option<&'a str>,
    expat: Option<&'a str>,
    meson: Option<&'a str>,
    ninja: Option<&'a str>,
    pkg_config: Option<&'a str>,
    systemd: Option<&'a str>,
}

impl<'a> DbusBroker<'a> {
    /// Creates a builder for D-Bus broker.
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

    /// Uses an existing Systemd overlay.
    #[must_use]
    pub fn with_systemd(mut self, systemd: &'a str) -> Self {
        self.systemd = Some(systemd);
        self
    }

    /// Builds the D-Bus broker overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source compilation, or artifact
    /// registration fails.
    #[expect(
        clippy::too_many_lines,
        reason = "D-Bus runtime configuration and overlay packaging form one build step"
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
        let expat = match self.expat {
            Some(digest) => digest.to_string(),
            None => Expat::new().build(context).await?,
        };
        let systemd = match self.systemd {
            Some(digest) => digest.to_string(),
            None => Systemd::new().build(context).await?,
        };

        let name = "dbus-broker";
        let version = "37";
        let path = format!(
            "https://github.com/bus1/dbus-broker/releases/download/v{version}/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let cpython_path = get_env_key(&cpython);
        let expat_path = get_env_key(&expat);
        let meson_path = get_env_key(&meson);
        let ninja_path = get_env_key(&ninja);
        let pkg_config_path = get_env_key(&pkg_config);
        let systemd_path = get_env_key(&systemd);
        let script = formatdoc! {r#"
            mkdir -p "$VORPAL_OUTPUT" "$PWD/pkgconfig"
            cp "{systemd_path}/usr/share/pkgconfig/systemd.pc" "$PWD/pkgconfig/systemd.pc"
            cp "{systemd_path}/usr/lib/pkgconfig/libsystemd.pc" "$PWD/pkgconfig/libsystemd.pc"
            sed -i 's|^prefix=/usr$|prefix={systemd_path}/usr|' "$PWD/pkgconfig/libsystemd.pc"
            sed -i '/^Requires.private:/d' "$PWD/pkgconfig/libsystemd.pc"
            export PATH="{cpython_path}/bin:{meson_path}/bin:{ninja_path}/bin:{pkg_config_path}/bin:$PATH"
            export PKG_CONFIG_PATH="$PWD/pkgconfig:{expat_path}/lib/pkgconfig"
            export CPPFLAGS="-I{systemd_path}/usr/include -I{expat_path}/include"
            export CFLAGS="$CPPFLAGS"
            export LDFLAGS="-L{systemd_path}/usr/lib -L{expat_path}/lib"
            export LIBRARY_PATH="{systemd_path}/usr/lib:{expat_path}/lib"
            export LD_LIBRARY_PATH="{systemd_path}/usr/lib:{expat_path}/lib"
            pushd ./source/{name}/{name}-{version}
            meson setup build \
                --prefix=/usr \
                --buildtype=release \
                -Dlauncher=true \
                -Ddocs=false \
                -Dtests=false \
                -Daudit=false \
                -Dselinux=false \
                -Dapparmor=false
            ninja -C build
            DESTDIR="$VORPAL_OUTPUT" meson install -C build

            mkdir -p "$VORPAL_OUTPUT/usr/lib" "$VORPAL_OUTPUT/usr/share/dbus-1"
            cp -a "{expat_path}"/lib/libexpat.so* "$VORPAL_OUTPUT/usr/lib/"
            mkdir -p "$VORPAL_OUTPUT/usr/share/dbus-1/system.d" \
                "$VORPAL_OUTPUT/usr/share/dbus-1/session.d" \
                "$VORPAL_OUTPUT/usr/share/dbus-1/services" \
                "$VORPAL_OUTPUT/usr/share/dbus-1/system-services"
            cat > "$VORPAL_OUTPUT/usr/share/dbus-1/system.conf" <<'EOF'
            <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
             "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
            <busconfig>
              <type>system</type>
              <user>messagebus</user>
              <listen>unix:path=/run/dbus/system_bus_socket</listen>
              <auth>EXTERNAL</auth>
              <standard_system_servicedirs/>
              <policy context="default">
                <allow user="*"/>
                <deny own="*"/>
                <deny send_type="method_call"/>
                <allow send_type="signal"/>
                <allow send_requested_reply="true" send_type="method_return"/>
                <allow send_requested_reply="true" send_type="error"/>
                <allow receive_type="method_call"/>
                <allow receive_type="method_return"/>
                <allow receive_type="error"/>
                <allow receive_type="signal"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus.Introspectable"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus.Properties"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus.Containers1"/>
                <deny send_destination="org.freedesktop.DBus"
                      send_interface="org.freedesktop.DBus"
                      send_member="UpdateActivationEnvironment"/>
                <deny send_destination="org.freedesktop.DBus"
                      send_interface="org.freedesktop.DBus.Debug.Stats"/>
                <deny send_destination="org.freedesktop.DBus"
                      send_interface="org.freedesktop.systemd1.Activator"/>
              </policy>
              <policy user="root">
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.systemd1.Activator"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus.Monitoring"/>
                <allow send_destination="org.freedesktop.DBus"
                       send_interface="org.freedesktop.DBus.Debug.Stats"/>
              </policy>
              <includedir>system.d</includedir>
              <includedir>/etc/dbus-1/system.d</includedir>
              <include ignore_missing="yes">/etc/dbus-1/system-local.conf</include>
            </busconfig>
            EOF
            cat > "$VORPAL_OUTPUT/usr/share/dbus-1/session.conf" <<'EOF'
            <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
             "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
            <busconfig>
              <type>session</type>
              <keep_umask/>
              <listen>unix:tmpdir=/tmp</listen>
              <auth>EXTERNAL</auth>
              <standard_session_servicedirs/>
              <policy context="default">
                <allow send_destination="*" eavesdrop="true"/>
                <allow eavesdrop="true"/>
                <allow own="*"/>
              </policy>
              <includedir>session.d</includedir>
              <includedir>/etc/dbus-1/session.d</includedir>
              <include ignore_missing="yes">/etc/dbus-1/session-local.conf</include>
            </busconfig>
            EOF
            mkdir -p "$VORPAL_OUTPUT/usr/lib/systemd/system/sockets.target.wants" \
                "$VORPAL_OUTPUT/usr/lib/systemd/user/sockets.target.wants"
            cat > "$VORPAL_OUTPUT/usr/lib/systemd/system/dbus.socket" <<'EOF'
            [Unit]
            Description=D-Bus System Message Bus Socket

            [Socket]
            ListenStream=/run/dbus/system_bus_socket
            EOF
            ln -s ../dbus.socket \
                "$VORPAL_OUTPUT/usr/lib/systemd/system/sockets.target.wants/dbus.socket"
            cat > "$VORPAL_OUTPUT/usr/lib/systemd/user/dbus.socket" <<'EOF'
            [Unit]
            Description=D-Bus User Message Bus Socket

            [Socket]
            ListenStream=%t/bus
            EOF
            ln -s ../dbus.socket \
                "$VORPAL_OUTPUT/usr/lib/systemd/user/sockets.target.wants/dbus.socket"
            for path in \
                usr/bin/dbus-broker \
                usr/bin/dbus-broker-launch \
                usr/lib/systemd/system/dbus-broker.service \
                usr/lib/systemd/user/dbus-broker.service; do
                test -e "$VORPAL_OUTPUT/$path"
            done
            for path in "$VORPAL_OUTPUT"/*; do
                [ -e "$path" ] || [ -L "$path" ] || continue
                case "$(basename "$path")" in
                    usr|etc|var) ;;
                    *) echo "unexpected D-Bus broker overlay entry: $path" >&2; exit 1 ;;
                esac
            done
        "#,
            name = name,
            version = version,
            cpython_path = cpython_path,
            expat_path = expat_path,
            meson_path = meson_path,
            ninja_path = ninja_path,
            pkg_config_path = pkg_config_path,
            systemd_path = systemd_path,
        };
        let steps = vec![
            step::shell(
                context,
                &[meson, ninja, pkg_config, cpython, expat, systemd],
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
