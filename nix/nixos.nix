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
  file = "xdg/ses/config.toml";
in
{
  imports = [ (import ./authentication.nix { inherit self; }) ];
  options.programs.ses = common.options // {
    integrations = {
      networkManager.enable = lib.mkEnableOption "NetworkManager for SES";
      bluetooth.enable = lib.mkEnableOption "Bluetooth support through BlueZ";
      upower.enable = lib.mkEnableOption "UPower battery reporting";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = common.packages;
    fonts.packages = lib.mkIf (cfg.fontPackages != [ ]) cfg.fontPackages;

    # A package-only installation leaves both XDG configuration trees alone.
    environment.etc.${file} = lib.mkIf common.managed {
      source = common.configFile;
    };

    systemd.user.services.ses = lib.mkIf cfg.systemd.enable {
      description = "Serial Experiments Shell";
      wantedBy = [ cfg.systemd.target ];
      after = [ "graphical-session-pre.target" ];
      partOf = [ cfg.systemd.target ];
      unitConfig = {
        ConditionEnvironment = "WAYLAND_DISPLAY";
        # Without managed settings SES itself loads the user's XDG file.
        # An explicit system path must never override a personal file.
        ConditionPathExists = lib.mkIf common.managed "!%E/ses/config.toml";
      };
      enableDefaultPath = false;
      reloadTriggers = lib.optional common.managed common.configFile;
      serviceConfig = common.service "/etc/${file}";
    };

    # These are independent of the UI's module visibility settings.
    networking.networkmanager.enable = lib.mkIf cfg.integrations.networkManager.enable (
      lib.mkDefault true
    );
    hardware.bluetooth.enable = lib.mkIf cfg.integrations.bluetooth.enable (lib.mkDefault true);
    services.upower.enable = lib.mkIf cfg.integrations.upower.enable (lib.mkDefault true);
  };
}
