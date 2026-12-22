# A read-only bar for a laptop. Match output names to the compositor.
{ pkgs, ... }:
{
  enable = true;
  fontPackages = with pkgs; [
    jetbrains-mono
    nerd-fonts.jetbrains-mono
    noto-fonts-cjk-sans
  ];
  settings = {
    services.readOnly = true;
    bar = {
      left = [ "workspaces" ];
      center = [ "clock" ];
      right = [
        "audio"
        "battery"
      ];
      iconOnly = [ "audio" ];
    };
    outputs."DP-1" = {
      height = 30;
      right = [ "audio" ];
      iconOnly = [ ];
    };
    modules = {
      media = false;
      calendar = false;
      launcher = false;
      notifications = false;
      clipboard = false;
      tray = false;
    };
  };
}
