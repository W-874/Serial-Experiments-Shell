{ self }:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.ses;
  common = import ./common.nix {
    inherit
      self
      lib
      pkgs
      cfg
      ;
  };
in
{
  options.programs.ses = common.options;

  config = lib.mkIf cfg.enable {
    home.packages = common.packages ++ cfg.fontPackages;
    fonts.fontconfig.enable = lib.mkIf (cfg.fontPackages != [ ]) (lib.mkDefault true);
    xdg.configFile."ses/config.toml" = lib.mkIf common.managed { source = common.configFile; };

    systemd.user.services.ses = lib.mkIf cfg.systemd.enable {
      Unit = {
        Description = "Serial Experiments Shell";
        After = [ "graphical-session-pre.target" ];
        PartOf = [ cfg.systemd.target ];
        ConditionEnvironment = "WAYLAND_DISPLAY";
        X-Reload-Triggers = lib.optional common.managed common.configFile;
      };
      Service = common.service "%E/ses/config.toml";
      Install.WantedBy = [ cfg.systemd.target ];
    };
  };
}
