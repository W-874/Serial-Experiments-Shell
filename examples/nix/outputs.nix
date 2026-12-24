# Replace these names with the output names shown by "ses stats".
{ inputs, lib, ... }:
{
  programs.ses = {
    enable = true;
    settings = lib.recursiveUpdate inputs.ses.presets.clock {
      outputs."eDP-1".layout.right = [
        "audio"
        "battery"
      ];
      outputs."HDMI-A-1".layout = {
        height = 30;
        left = [ "workspaces" ];
        center = [ ];
        right = [ "clock" ];
      };
    };
  };
}
