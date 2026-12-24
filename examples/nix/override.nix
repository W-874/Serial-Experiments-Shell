{ inputs, lib, ... }:
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    settings = lib.recursiveUpdate inputs.ses.presets.daily {
      theme = {
        preset = "ses";
        accent = "#7dcfff";
      };
      layout.height = 26;
      modules = {
        bluetooth.enable = false;
        wallpaper.enable = true;
      };
    };
  };
}
