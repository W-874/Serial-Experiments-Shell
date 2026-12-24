# NixOS. This example selects a login manager. Check existing services first.
{ inputs, pkgs, ... }:
{
  imports = [ inputs.ses.nixosModules.default ];
  programs.niri.enable = true;
  services.ses.greeter = {
    enable = true;
    rememberUser = true;
    rememberSession = true;
    defaultSession = "niri";
    sessions = {
      niri = [ "${pkgs.niri}/bin/niri-session" ];
      sway = [ "${pkgs.sway}/bin/sway" ];
    };
    theme.preset = "ses";
    authentication.wallpaper = {
      blur = 32;
      dim = 0.35;
    };
  };
}
