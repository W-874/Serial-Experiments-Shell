{
  programs.ses = {
    enable = true;
    settings = {
      modules = {
        wallpaper = {
          enable = true;
        };
      };
      layout = {
        center = [ "clock" ];
      };
      outputs = {
        DP-1 = {
          layout = {
            left = [ "launcher" "workspaces" ];
            right = [ "tray" "audio" "network" ];
          };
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
        DP-2 = {
          enable = false;
        };
      };
    };
  };
}
