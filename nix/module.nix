{ self }:

{ config, lib, pkgs, ... }:

let
  cfg = config.services.vorpal;
  system = pkgs.stdenv.hostPlatform.system;
in
{
  options.services.vorpal = {
    enable = lib.mkEnableOption "Vorpal build system services";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${system}.vorpal;
      defaultText = "the vorpal package from this flake";
      description = "Vorpal package to run.";
    };

    user = lib.mkOption {
      type = lib.types.str;
      example = "alice";
      description = ''
        Existing login user that owns the Vorpal store and runs the services.
        Vorpal's client writes directly to /var/lib/vorpal, so this should be
        the user who invokes `vorpal build`.
      '';
    };

    group = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Group for the service. Defaults to the user's primary group.";
    };

    services = lib.mkOption {
      type = lib.types.listOf (lib.types.enum [ "agent" "registry" "worker" ]);
      default = [ "agent" "registry" "worker" ];
      description = "Vorpal services to run.";
    };

    docker.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Enable Docker and give the Vorpal service access to the Docker socket.";
    };

    nixLd.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Enable nix-ld for the dynamically linked Linux binaries produced by
        Vorpal's language toolchains. These binaries run directly on the host
        when evaluating build configurations.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = cfg.user != "";
        message = "services.vorpal.user must name the login user that invokes vorpal.";
      }
    ];

    programs.nix-ld = lib.mkIf cfg.nixLd.enable {
      enable = true;
      libraries = with pkgs; [
        stdenv.cc.cc.lib
      ];
    };

    environment.systemPackages = [ cfg.package ];

    virtualisation.docker.enable = lib.mkIf cfg.docker.enable true;

    systemd.services.vorpal = {
      description = "Vorpal Build System Services";
      wantedBy = [ "multi-user.target" ];
      after = [ "network.target" ] ++ lib.optional cfg.docker.enable "docker.service";
      wants = lib.optional cfg.docker.enable "docker.service";

      path = with pkgs; [
        bash
        bubblewrap
        coreutils
        docker-client
        gnutar
      ];

      serviceConfig = lib.mkMerge [
        {
          Type = "simple";
          User = cfg.user;
          StateDirectory = "vorpal";
          ExecStartPre = "${cfg.package}/bin/vorpal system keys generate";
          ExecStart = "${cfg.package}/bin/vorpal system services start --services ${lib.concatStringsSep "," cfg.services}";
          Restart = "on-failure";
          RestartSec = 5;
        }
        (lib.mkIf (cfg.group != null) { Group = cfg.group; })
        (lib.mkIf cfg.docker.enable { SupplementaryGroups = [ "docker" ]; })
      ];
    };
  };
}
