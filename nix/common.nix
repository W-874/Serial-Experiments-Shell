{
  self,
  lib,
  pkgs,
  cfg,
}:

let
  format = pkgs.formats.toml { };
  external = cfg.configFile or null;
  managed = cfg.settings != null || external != null;
  generated =
    if cfg.settings != null && external != null then
      throw "programs.ses.settings and programs.ses.configFile cannot both be set"
    else if external != null then external
    else format.generate "ses.toml" cfg.settings;
  exe = lib.getExe' cfg.package "ses";
in
{
  inherit managed;
  options = {
    configFile = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = "Independent TOML file. Mutually exclusive with settings.";
    };
    enable = lib.mkEnableOption "Serial Experiments Shell";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "ses.packages.\${pkgs.stdenv.hostPlatform.system}.default";
      description = "Package providing the ses executable.";
    };

    settings = lib.mkOption {
      type = lib.types.nullOr (lib.types.addCheck format.type builtins.isAttrs);
      default = null;
      example = lib.literalExpression ''
        {
          version = 2;
          modules.tray.enable = true;
          layout.right = [ "tray" "audio" ];
          outputs."DP-1".layout.height = 30;
          outputs."HDMI-A-1".enable = false;
          theme.font = "JetBrains Mono";
          theme.preset = "tokyo-night";
          compositor.adapter = "auto";
        }
      '';
      description = ''
        Native SES settings, for example inputs.ses.presets.daily.
        Leave both settings and configFile null to keep a handwritten file.
        An empty set enables no optional modules. Runtime relative paths
        start in the installed configuration directory.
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
    ExecStart = "${exe} daemon" + lib.optionalString managed " --config ${path}";
    ExecReload = "${exe} reload";
    # Keep helpers in this unit. The launcher starts desktop apps as
    # independent transient user services, including terminal entries.
    KillMode = "control-group";
    Environment = "SES_SYSTEMD_RUN=${lib.getExe' pkgs.systemd "systemd-run"}";
    Restart = "on-failure";
    RestartSec = "3s";
  };
}
