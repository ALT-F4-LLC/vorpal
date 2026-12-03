use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::{bail, Result};
use indoc::formatdoc;
use std::path::{Component, Path};

/// Artifact containing selected Linux firmware files and their licenses.
#[derive(Default)]
pub struct LinuxFirmware<'a> {
    paths: Vec<&'a str>,
}

impl<'a> LinuxFirmware<'a> {
    /// Creates a builder that copies the complete firmware tree.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects firmware paths relative to the source tree; an empty list copies all files.
    #[must_use]
    pub fn with_paths(mut self, paths: Vec<&'a str>) -> Self {
        self.paths = paths;
        self
    }

    /// Builds the Linux firmware artifact.
    ///
    /// # Errors
    ///
    /// Returns an error if a selected path is unsafe or absent, or source registration fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        for path in &self.paths {
            let path_ref = Path::new(path);
            if path.is_empty()
                || path_ref.is_absolute()
                || path_ref
                    .components()
                    .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
            {
                bail!("invalid Linux firmware path: {path:?}");
            }
        }

        let name = "linux-firmware";
        let version = "20251111";
        let path = format!(
            "https://mirrors.edge.kernel.org/pub/linux/kernel/firmware/{name}-{version}.tar.xz"
        );
        let source = ArtifactSource::new(name, &path).build();
        let copy_paths = self
            .paths
            .iter()
            .map(|path| shell_quote(path))
            .collect::<Vec<_>>()
            .join(" ");
        let copy_script = if self.paths.is_empty() {
            "cp -a . \"$VORPAL_OUTPUT/usr/lib/firmware/\"".to_string()
        } else {
            formatdoc! {"
                for selected_path in {copy_paths}; do
                    if [ ! -e \"$selected_path\" ]; then
                        echo \"selected firmware path does not exist: $selected_path\" >&2
                        exit 1
                    fi
                    target_dir=\"$VORPAL_OUTPUT/usr/lib/firmware/$(dirname \"$selected_path\")\"
                    mkdir -p \"$target_dir\"
                    cp -a \"$selected_path\" \"$target_dir/\"
                done",
            }
        };
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT/usr/lib/firmware\" \
                \"$VORPAL_OUTPUT/usr/share/licenses/{name}\"
            pushd ./source/{name}/{name}-{version}
            {copy_script}
            for license in WHENCE LICENCE.* LICENSE.*; do
                if [ -e \"$license\" ]; then
                    cp -a \"$license\" \"$VORPAL_OUTPUT/usr/share/licenses/{name}/\"
                fi
            done",
        };
        let steps = vec![step::shell(context, &[], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![source])
            .build(context)
            .await
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
