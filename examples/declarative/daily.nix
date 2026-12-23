{
  programs.ses = {
    enable = true;
    settings = {
      theme = {
        preset = "ses";
        accent = "#7dcfff";
        radius = 0;
      };
      modules = {
        clock = {
          format = "%H:%M";
        };
        audio = {
          volumeLimit = 100;
        };
        wallpaper = {
          enable = true;
          mode = "fill";
        };
        tray = {
          enable = true;
        };
        notifications = {
          enable = true;
          timeoutMs = 5000;
          maxVisible = 3;
        };
        clipboard = {
          enable = true;
          historyLimit = 100;
        };
        media = {
          enable = true;
        };
      };
      layout = {
        height = 26;
        left = [ "launcher" "workspaces" "window-title" ];
        center = [ "clock" ];
        right = [ "tray" "network" "audio" "brightness" "battery" "control-center" "power" ];
        control-center = [ "microphone" "clipboard" "notifications" "power-profiles" ];
        hidden = [ "media" ];
      };
    };
  };
}
