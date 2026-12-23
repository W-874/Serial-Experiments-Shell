{
  self,
  lib,
  pkgs,
  cfg,
}:

let
  format = pkgs.formats.toml { };
  generated = format.generate "ses.toml" cfg.settings;
  exe = lib.getExe' cfg.package "ses";
in
{
  options = {
    enable = lib.mkEnableOption "Serial Experiments Shell";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "ses.packages.\${pkgs.stdenv.hostPlatform.system}.default";
      description = "Package providing the ses executable.";
    };

    settings = lib.mkOption {
      type = lib.types.addCheck format.type builtins.isAttrs;
      default = { };
      example = lib.literalExpression ''
        {
          modules = { tray = true; notifications = false; };
          bar.right = [ "tray" "audio" "control-center" ];
          outputs."DP-1".height = 30;
          outputs."HDMI-A-1".enable = false;
          theme.font = "JetBrains Mono";
          theme.preset = "tokyo-night";
          compositor.adapter = "auto";
        }
      '';
      description = ''
        SES TOML settings. Omitted fields use the executable's defaults.
        Use Nix paths for public assets. Never include credentials or
        private files here because the result is stored in the Nix store.
      '';
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      example = lib.literalExpression "[ pkgs.foot ]";
      description = "Additional programs to install alongside SES.";
    };

    fontPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      example = lib.literalExpression ''
        [ pkgs.jetbrains-mono pkgs.noto-fonts-cjk-sans pkgs.nerd-fonts.jetbrains-mono ]
      '';
      description = ''
        Fonts to make available through Fontconfig. Select their families
        in settings.theme. The SES package itself does not contain fonts.
      '';
    };

    systemd = {
      enable = lib.mkEnableOption "the SES graphical session user service";
      target = lib.mkOption {
        type = lib.types.strMatching "[a-zA-Z0-9@_.:-]+\\.target";
        default = "graphical-session.target";
        description = "User session target that starts and stops ses.service.";
      };
    };
  };

  packages = [
    cfg.package
  ]
  ++ cfg.extraPackages
  ++ lib.optional (cfg.fontPackages != [ ]) pkgs.fontconfig;

  # Let the real parser validate the final document, without opening runtime resources.
  # Cross builds cannot normally run a target executable on the build host.
  configFile =
    if pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform then
      pkgs.runCommand "ses-config.toml" { preferLocalBuild = true; } ''
        ${exe} check-config --schema-only --config ${generated}
        cp ${generated} "$out"
      ''
    else
      generated;

  # Use the installed link rather than its immutable target so that a
  # configuration switch and 'ses reload' see the new generation.
  service = path: {
    Type = "exec";
    ExecStart = "${exe} daemon --config ${path}";
    ExecReload = "${exe} reload";
    # Keep helpers in this unit. The launcher starts desktop apps as
    # independent transient user services, including terminal entries.
    KillMode = "control-group";
    Environment = "SES_SYSTEMD_RUN=${lib.getExe' pkgs.systemd "systemd-run"}";
    Restart = "on-failure";
    RestartSec = "3s";
  };
}
