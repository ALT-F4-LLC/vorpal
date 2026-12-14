{
  description = "Vorpal build system";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      systems = [ "aarch64-linux" "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = system: import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
    in
    {
      packages = forAllSystems (system:
        let
          pkgs = pkgsFor system;
          rustToolchain = pkgs.rust-bin.stable."1.100.0".minimal;
          rustPlatform = pkgs.makeRustPlatform {
            cargo = rustToolchain;
            rustc = rustToolchain;
          };
        in
        {
          default = self.packages.${system}.vorpal;
          vorpal = pkgs.callPackage ./nix/package.nix {
            inherit rustPlatform;
            src = self;
            gitRev = self.shortRev or self.dirtyShortRev or "unknown";
          };
        });

      checks = forAllSystems (system: {
        nixos = import ./nix/test.nix {
          inherit self;
          pkgs = pkgsFor system;
        };
      });

      nixosModules.default = import ./nix/module.nix { inherit self; };
      nixosModules.vorpal = self.nixosModules.default;
    };
}
