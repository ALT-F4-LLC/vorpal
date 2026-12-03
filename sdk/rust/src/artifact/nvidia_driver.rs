use crate::{
    api::artifact::ArtifactSystem::X8664Linux,
    artifact::{elfutils::Elfutils, get_env_key, kmod::Kmod, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::Result;
use indoc::formatdoc;

/// Artifact for NVIDIA's proprietary Linux driver.
pub struct NvidiaDriver<'a> {
    kernel: &'a str,
    kmod: Option<&'a str>,
}

impl<'a> NvidiaDriver<'a> {
    /// Creates a builder for NVIDIA's proprietary driver for `kernel`.
    #[must_use]
    pub fn new(kernel: &'a str) -> Self {
        Self { kernel, kmod: None }
    }

    /// Uses an existing kmod artifact.
    #[must_use]
    pub fn with_kmod(mut self, kmod: &'a str) -> Self {
        self.kmod = Some(kmod);
        self
    }

    /// Builds the proprietary driver overlay and its kernel modules.
    ///
    /// # Errors
    ///
    /// Returns an error if a dependency, source, module, or artifact fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let kmod = match self.kmod {
            Some(digest) => digest.to_string(),
            None => Kmod::new().build(context).await?,
        };
        let elfutils = Elfutils::new().build(context).await?;
        let name = "nvidia-driver";
        let version = "580.178.04";
        let source_path = format!(
            "https://download.nvidia.com/XFree86/Linux-x86_64/{version}/NVIDIA-Linux-x86_64-{version}.run"
        );
        let source = ArtifactSource::new(name, &source_path).build();
        let kernel_path = get_env_key(self.kernel);
        let kmod_path = get_env_key(&kmod);
        let elfutils_path = get_env_key(&elfutils);
        let script = render_script(version, &kernel_path, &kmod_path, &elfutils_path);
        let steps = vec![
            step::shell(
                context,
                &[self.kernel.to_string(), kmod, elfutils],
                &[],
                script,
                &[],
            )
            .await?,
        ];

        Artifact::new(name, steps, vec![X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}

fn render_script(version: &str, kernel_path: &str, kmod_path: &str, elfutils_path: &str) -> String {
    formatdoc! {"
        export LD_LIBRARY_PATH=\"{elfutils_path}/lib:{kmod_path}/lib${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"
        mkdir -p \"$VORPAL_OUTPUT\"
        sh ./source/nvidia-driver/NVIDIA-Linux-x86_64-{version}.run --extract-only --target nvidia
        test -d nvidia/kernel

        KREL=$(cat \"{kernel_path}/build/include/config/kernel.release\")
        SYSSRC=\"{kernel_path}/build\" SYSOUT=\"{kernel_path}/build\" \
            make -C nvidia/kernel -j\"$(nproc)\"

        MODULE_DIR=\"$VORPAL_OUTPUT/lib/modules/$KREL/extra\"
        mkdir -p \"$MODULE_DIR\"
        for module in nvidia nvidia-modeset nvidia-drm nvidia-uvm; do
            test -s \"nvidia/kernel/$module.ko\"
            install -m 644 \"nvidia/kernel/$module.ko\" \"$MODULE_DIR/$module.ko\"
            strip --strip-debug \"$MODULE_DIR/$module.ko\"
        done
        vermagic=$(\"{kmod_path}/sbin/modinfo\" -F vermagic \"$MODULE_DIR/nvidia.ko\")
        if [ \"${{vermagic%% *}}\" != \"$KREL\" ]; then
            echo \"nvidia.ko vermagic $vermagic does not match kernel release $KREL\" >&2
            exit 1
        fi
        drm_params=$(\"{kmod_path}/sbin/modinfo\" -p \"$MODULE_DIR/nvidia-drm.ko\")
        if ! printf '%s\\n' \"$drm_params\" | grep -q '^modeset:' || \
            ! printf '%s\\n' \"$drm_params\" | grep -q '^fbdev:'; then
            echo \"nvidia-drm lacks modeset or fbdev module parameters\" >&2
            exit 1
        fi

        DRIVER_LIB=\"$VORPAL_OUTPUT/usr/lib/opengl-driver/lib\"
        mkdir -p \"$DRIVER_LIB/gbm\" \
            \"$VORPAL_OUTPUT/usr/lib/opengl-driver/share/glvnd/egl_vendor.d\" \
            \"$VORPAL_OUTPUT/usr/share/egl/egl_external_platform.d\" \
            \"$VORPAL_OUTPUT/usr/bin\" \
            \"$VORPAL_OUTPUT/usr/lib/firmware/nvidia/{version}\" \
            \"$VORPAL_OUTPUT/etc/modprobe.d\" \
            \"$VORPAL_OUTPUT/usr/lib/udev/rules.d\" \
            \"$VORPAL_OUTPUT/usr/share/licenses/nvidia-driver\"

        for library in libEGL_nvidia libGLESv2_nvidia libGLESv1_CM_nvidia \
            libnvidia-eglcore libnvidia-glcore libnvidia-glsi libnvidia-tls \
            libnvidia-gpucomp libnvidia-glvkspirv libnvidia-allocator \
            libnvidia-ml; do
            library_file=$(find nvidia -type f -name \"$library.so.*\" \
                ! -path '*/32/*' ! -path '*/lib32/*' -print -quit)
            if [ -z \"$library_file\" ]; then
                echo \"required NVIDIA library $library is missing\" >&2
                exit 1
            fi
            if ! readelf -h \"$library_file\" | grep -q 'Class:.*ELF64'; then
                echo \"required NVIDIA library $library is not ELF64\" >&2
                exit 1
            fi
            library_file_name=$(basename \"$library_file\")
            install -m 755 \"$library_file\" \"$DRIVER_LIB/$library_file_name\"
            soname=$(readelf -d \"$library_file\" | sed -n 's/.*(SONAME).*\\[\\(.*\\)\\].*/\\1/p')
            if [ -z \"$soname\" ]; then
                echo \"could not read SONAME for $library_file\" >&2
                exit 1
            fi
            if [ \"$soname\" != \"$library_file_name\" ]; then
                ln -sfn \"$library_file_name\" \"$DRIVER_LIB/$soname\"
            fi
            ln -sfn \"$soname\" \"$DRIVER_LIB/$library.so\"
        done

        for library in libnvidia-egl-gbm libnvidia-egl-wayland libnvidia-egl-wayland2; do
            library_file=$(find nvidia -type f -name \"$library.so.*\" \
                ! -path '*/32/*' ! -path '*/lib32/*' -print -quit)
            if [ -n \"$library_file\" ]; then
                if ! readelf -h \"$library_file\" | grep -q 'Class:.*ELF64'; then
                    echo \"optional NVIDIA library $library is not ELF64\" >&2
                    exit 1
                fi
                library_file_name=$(basename \"$library_file\")
                install -m 755 \"$library_file\" \"$DRIVER_LIB/$library_file_name\"
                soname=$(readelf -d \"$library_file\" | sed -n 's/.*(SONAME).*\\[\\(.*\\)\\].*/\\1/p')
                test -n \"$soname\"
                if [ \"$soname\" != \"$library_file_name\" ]; then
                    ln -sfn \"$library_file_name\" \"$DRIVER_LIB/$soname\"
                fi
                ln -sfn \"$soname\" \"$DRIVER_LIB/$library.so\"
            fi
        done
        ln -sfn ../libnvidia-allocator.so.1 \"$DRIVER_LIB/gbm/nvidia-drm_gbm.so\"

        install -m 644 nvidia/10_nvidia.json \
            \"$VORPAL_OUTPUT/usr/lib/opengl-driver/share/glvnd/egl_vendor.d/10_nvidia.json\"
        for platform_json in 10_nvidia_wayland.json 15_nvidia_gbm.json; do
            install -m 644 \"nvidia/$platform_json\" \
                \"$VORPAL_OUTPUT/usr/share/egl/egl_external_platform.d/$platform_json\"
        done

        for binary in nvidia-smi nvidia-modprobe; do
            binary_path=$(find nvidia -type f -name \"$binary\" -print -quit)
            test -n \"$binary_path\"
            install -m 755 \"$binary_path\" \"$VORPAL_OUTPUT/usr/bin/$binary\"
        done
        cp -a nvidia/firmware/*.bin \"$VORPAL_OUTPUT/usr/lib/firmware/nvidia/{version}/\"
        install -m 644 nvidia/LICENSE \"$VORPAL_OUTPUT/usr/share/licenses/nvidia-driver/LICENSE\"

        cat > \"$VORPAL_OUTPUT/etc/modprobe.d/nvidia.conf\" <<'EOF'
        blacklist nouveau
        options nvidia-drm modeset=1 fbdev=1
        softdep nvidia post: nvidia-modeset nvidia-drm nvidia-uvm
        EOF
        cat > \"$VORPAL_OUTPUT/usr/lib/udev/rules.d/60-nvidia.rules\" <<'EOF'
        ACTION==\"add|bind\", ATTR{{vendor}}==\"0x10de\", ATTR{{class}}==\"0x03[0-9]*\", \\
            DRIVER==\"nvidia\", \\
            RUN+=\"/usr/bin/nvidia-modprobe -c255\", \\
            RUN+=\"/usr/bin/nvidia-modprobe -c0\", \\
            RUN+=\"/usr/bin/nvidia-modprobe -m\", \\
            RUN+=\"/usr/bin/nvidia-modprobe -c0 -u\"
        EOF",
        version = version,
        kernel_path = kernel_path,
        kmod_path = kmod_path,
        elfutils_path = elfutils_path,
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
        let script = render_script("580.178.04", "/kernel", "/kmod", "/elfutils");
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
