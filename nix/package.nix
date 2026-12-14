{
  lib,
  rustPlatform,
  src,
  gitRev ? "unknown",
  bash,
  bubblewrap,
  coreutils,
  cmake,
  docker-client,
  gnutar,
  makeWrapper,
  perl,
  pkg-config,
  protobuf,
  xz,
  zstd,
}:

rustPlatform.buildRustPackage rec {
  pname = "vorpal";
  version = "0.6.0";

  inherit src;

  cargoLock = {
    lockFile = "${src}/Cargo.lock";
  };

  env.VORPAL_GIT_HASH = gitRev;

  cargoBuildFlags = [ "--package" "vorpal-cli" ];
  cargoTestFlags = [ "--package" "vorpal-cli" ];

  preBuild = ''
    unset AWS_LC_SYS_USE_SYSTEM
  '';

  nativeBuildInputs = [
    cmake
    makeWrapper
    perl
    pkg-config
    protobuf
  ];

  buildInputs = [
    xz
    zstd
  ];

  postInstall = ''
    wrapProgram $out/bin/vorpal \
      --prefix PATH : ${lib.makeBinPath [
        bash
        bubblewrap
        coreutils
        docker-client
        gnutar
      ]}
  '';

  meta = {
    description = "Build system that works as code";
    homepage = "https://github.com/ALT-F4-LLC/vorpal";
    license = lib.licenses.asl20;
    mainProgram = "vorpal";
    platforms = [
      "aarch64-linux"
      "x86_64-linux"
    ];
  };
}
