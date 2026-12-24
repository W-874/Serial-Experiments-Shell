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
    version = 2;
    services.readOnly = true;
    layout = {
      left = [ "workspaces" ];
      center = [ "clock" ];
      right = [
        "audio"
        "battery"
      ];
      iconOnly = [ "audio" ];
    };
    outputs."DP-1".layout = {
      height = 30;
      right = [ "audio" ];
      iconOnly = [ ];
    };
  };
}
