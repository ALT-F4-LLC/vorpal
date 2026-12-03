use crate::artifact::{cmake::Cmake, cpython::Cpython, ninja::Ninja};
use crate::{
    api::artifact::ArtifactSystem::{Aarch64Linux, X8664Linux},
    artifact::{get_env_key, step, Artifact, ArtifactSource},
    context::ConfigContext,
};
use anyhow::{bail, Result};
use indoc::formatdoc;

/// Artifact for a minimal LLVM runtime used by Mesa `llvmpipe` and `radeonsi`.
#[derive(Default)]
pub struct Llvm<'a> {
    cmake: Option<&'a str>,
    cpython: Option<&'a str>,
    ninja: Option<&'a str>,
}

impl<'a> Llvm<'a> {
    /// Creates a builder for LLVM.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses an existing `CMake` artifact.
    #[must_use]
    pub fn with_cmake(mut self, cmake: &'a str) -> Self {
        self.cmake = Some(cmake);
        self
    }

    /// Uses an existing `CPython` artifact.
    #[must_use]
    pub fn with_cpython(mut self, cpython: &'a str) -> Self {
        self.cpython = Some(cpython);
        self
    }

    /// Uses an existing Ninja artifact.
    #[must_use]
    pub fn with_ninja(mut self, ninja: &'a str) -> Self {
        self.ninja = Some(ninja);
        self
    }

    /// Builds the minimal LLVM artifact for the context's target system.
    ///
    /// # Errors
    ///
    /// Returns an error if the target system is unsupported or building fails.
    pub async fn build(self, context: &mut ConfigContext) -> Result<String> {
        let cmake = match self.cmake {
            Some(digest) => digest.to_string(),
            None => Cmake::new().build(context).await?,
        };
        let cpython = match self.cpython {
            Some(digest) => digest.to_string(),
            None => Cpython::new().build(context).await?,
        };
        let ninja = match self.ninja {
            Some(digest) => digest.to_string(),
            None => Ninja::new().build(context).await?,
        };

        let llvm_target = match context.get_system() {
            Aarch64Linux => "AArch64;AMDGPU",
            X8664Linux => "X86;AMDGPU",
            _ => bail!("unsupported system for llvm artifact"),
        };

        let name = "llvm";
        let version = "20.1.8";
        let base_url =
            format!("https://github.com/llvm/llvm-project/releases/download/llvmorg-{version}");
        let llvm_source =
            ArtifactSource::new(name, &format!("{base_url}/llvm-{version}.src.tar.xz")).build();
        let cmake_source = ArtifactSource::new(
            "llvm-cmake",
            &format!("{base_url}/cmake-{version}.src.tar.xz"),
        )
        .build();
        let third_party_source = ArtifactSource::new(
            "llvm-third-party",
            &format!("{base_url}/third-party-{version}.src.tar.xz"),
        )
        .build();

        let cmake_path = get_env_key(&cmake);
        let cpython_path = get_env_key(&cpython);
        let ninja_path = get_env_key(&ninja);
        let script = formatdoc! {"
            mkdir -p \"$VORPAL_OUTPUT\"
            ln -sfn \"$PWD/source/llvm-cmake/cmake-{version}.src\" \"$PWD/source/llvm/cmake\"
            ln -sfn \"$PWD/source/llvm-third-party/third-party-{version}.src\" \"$PWD/source/llvm/third-party\"
            export PATH=\"{cmake_path}/bin:{ninja_path}/bin:{cpython_path}/bin:$PATH\"
            cmake -G Ninja \
                -S \"$PWD/source/{name}/llvm-{version}.src\" \
                -B \"$PWD/llvm-build\" \
                -DCMAKE_MODULE_PATH=\"$PWD/source/llvm/cmake/Modules\" \
                -DLLVM_THIRD_PARTY_DIR=\"$PWD/source/llvm/third-party\" \
                -DCMAKE_BUILD_TYPE=Release \
                -DCMAKE_INSTALL_PREFIX=\"$VORPAL_OUTPUT\" \
                -DLLVM_TARGETS_TO_BUILD=\"{llvm_target}\" \
                -DLLVM_ENABLE_RTTI=ON \
                -DLLVM_BUILD_LLVM_DYLIB=ON \
                -DLLVM_LINK_LLVM_DYLIB=ON \
                -DLLVM_INSTALL_UTILS=OFF \
                -DLLVM_INCLUDE_TESTS=OFF \
                -DLLVM_INCLUDE_EXAMPLES=OFF \
                -DLLVM_INCLUDE_BENCHMARKS=OFF \
                -DLLVM_INCLUDE_DOCS=OFF \
                -DLLVM_ENABLE_BINDINGS=OFF \
                -DLLVM_ENABLE_ZSTD=OFF \
                -DLLVM_ENABLE_LIBXML2=OFF \
                -DLLVM_ENABLE_TERMINFO=OFF \
                -DLLVM_ENABLE_Z3_SOLVER=OFF \
                -DLLVM_ENABLE_OCAMLDOC=OFF \
                -DLLVM_ENABLE_ASSERTIONS=OFF
            ninja -C \"$PWD/llvm-build\"
            ninja -C \"$PWD/llvm-build\" install
            test -x \"$VORPAL_OUTPUT/bin/llvm-config\"
            test -e \"$VORPAL_OUTPUT/lib/libLLVM.so\"",
        };
        let steps = vec![step::shell(context, &[cmake, cpython, ninja], &[], script, &[]).await?];

        Artifact::new(name, steps, vec![Aarch64Linux, X8664Linux])
            .with_aliases(vec![format!("{name}:{version}")])
            .with_sources(vec![llvm_source, cmake_source, third_party_source])
            .build(context)
            .await
    }
}
