{ ... }:

{
  programs.ses = {
    enable = true;
    settings = {
      layout = {
        center = [ "clock" ];
      };
      modules = {
        wallpaper = {
          enable = true;
        };
      };
      outputs = {
        DP-1 = {
          layout = {
            left = [ "launcher" "workspaces" ];
            right = [ "tray" "audio" "network" ];
          };
          modules = {
            tray = {
              enable = true;
            };
          };
        };
        DP-2 = {
          enable = false;
        };
        HDMI-A-1 = {
          layout = {
            left = [ "workspaces" ];
            right = [ "window-title" ];
          };
          modules = {
            wallpaper = {
              color = "#192f40";
            };
          };
        };
      };
      version = 2;
    };
  };
}
