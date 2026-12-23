{
  programs.ses = {
    enable = true;
    settings = {
      version = 2;
      compositor = {
        adapter = "auto";
      };
      extensions = {
        nearby = {
          enable = false;
        };
      };
      layout = {
        center = [ "clock" ];
        control-center = [ "microphone" "night-light" "lock" ];
        enable = true;
        height = 26;
        hidden = [ "calendar" "media" ];
        iconOnly = [  ];
        left = [ "launcher" "workspaces" "window-title" ];
        right = [ "bluetooth" "network" "audio" "brightness" "battery" "control-center" "power" ];
      };
      modules = {
        audio = {
          enable = true;
          volumeLimit = 100;
        };
        battery = {
          enable = true;
        };
        bluetooth = {
          agent = false;
          enable = true;
        };
        brightness = {
          enable = true;
        };
        calendar = {
          enable = true;
        };
        clipboard = {
          enable = false;
          filterSensitive = true;
          historyLimit = 50;
          maxBytes = 16777216;
          privacy = false;
          shortNumberFilter = "strict";
        };
        clock = {
          enable = true;
          format = "%H:%M";
        };
        control-center = {
          enable = true;
        };
        display = {
          enable = false;
        };
        keyboard = {
          enable = false;
        };
        launcher = {
          enable = true;
          history = true;
          terminal = [  ];
        };
        lock = {
          enable = true;
        };
        media = {
          enable = true;
        };
        microphone = {
          enable = true;
        };
        nearby = {
          enable = false;
        };
        network = {
          agent = false;
          enable = true;
        };
        night-light = {
          enable = true;
        };
        notifications = {
          enable = false;
          historyLimit = 50;
          maxVisible = 3;
          popups = true;
          quiet = false;
          timeoutMs = 5000;
        };
        osd = {
          enable = false;
          margin = 48;
          output = "active";
          position = "bottom";
          timeoutMs = 1500;
        };
        power = {
          enable = true;
        };
        power-profiles = {
          enable = false;
        };
        tray = {
          enable = false;
          maxItems = 64;
        };
        wallpaper = {
          color = "#000000";
          enable = false;
          mode = "fill";
        };
        window-title = {
          enable = true;
        };
        workspaces = {
          enable = true;
        };
      };
      services = {
        externalAgents = false;
        readOnly = false;
      };
      theme = {
        cjkFont = "Noto Sans CJK SC";
        font = "JetBrains Mono";
        iconFont = "JetBrainsMono Nerd Font";
        preset = "ses";
        radius = 0;
        palette = {
          accent = "#7dcfff";
          background = "#000000";
          border = "#323232";
          danger = "#f7768e";
          disabled = "#555555";
          foreground = "#e5e5e5";
          hover = "#161616";
          onAccent = "#000000";
          secondary = "#a2a2a2";
          success = "#7dcfff";
          surface = "#000000";
          track = "#323232";
          warning = "#f7768e";
        };
      };
    };
  };
}
