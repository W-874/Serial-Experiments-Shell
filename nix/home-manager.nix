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
  options.programs.ses = common.options // {
    lock.enable = lib.mkEnableOption "the user lock client (requires a system PAM service)";
  };

  config = lib.mkIf (cfg.enable || cfg.lock.enable) {
    home.packages =
      lib.optionals cfg.enable common.packages
      ++ cfg.fontPackages
      ++ lib.optionals cfg.lock.enable [
        self.packages.${pkgs.stdenv.hostPlatform.system}.ses-lock
        pkgs.fontconfig
      ];
    fonts.fontconfig.enable = lib.mkIf (cfg.fontPackages != [ ]) (lib.mkDefault true);
    xdg.configFile."ses/config.toml" = lib.mkIf common.managed { source = common.configFile; };

    systemd.user.services.ses = lib.mkIf (cfg.enable && cfg.systemd.enable) {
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
