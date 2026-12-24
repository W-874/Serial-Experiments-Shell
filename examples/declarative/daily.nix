{ ... }:

{
  programs.ses = {
    enable = true;
    settings = {
      layout = {
        center = [ "workspaces" "clock" ];
        control-center = [ "microphone" "clipboard" "power-profiles" "lock" ];
        height = 26;
        hidden = [ "calendar" "media" ];
        left = [ "launcher" "window-title" ];
        right = [ "tray" "notifications" "bluetooth" "network" "audio" "brightness" "battery" "control-center" "power" ];
      };
      modules = {
        audio = {
          volumeLimit = 100;
        };
        bluetooth = {
          agent = true;
        };
        calendar = {
          enable = true;
        };
        clipboard = {
          enable = true;
          filterSensitive = true;
          historyLimit = 50;
          maxBytes = 16777216;
          privacy = false;
        };
        launcher = {
          history = true;
        };
        media = {
          enable = true;
        };
        network = {
          agent = false;
        };
        notifications = {
          enable = true;
          historyLimit = 50;
          maxVisible = 3;
          popups = true;
          quiet = false;
          timeoutMs = 5000;
        };
        osd = {
          enable = true;
        };
        tray = {
          enable = true;
        };
        wallpaper = {
          color = "#000000";
          enable = true;
          mode = "fill";
        };
      };
      services = {
        externalAgents = true;
      };
      theme = {
        preset = "ses";
      };
      version = 2;
    };
  };
}
