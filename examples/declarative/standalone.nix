{ ... }:

{
  programs.ses = {
    enable = true;
    settings = {
      layout = {
        enable = false;
      };
      modules = {
        audio = {
          enable = true;
        };
        battery = {
          enable = true;
        };
        bluetooth = {
          enable = true;
        };
        brightness = {
          enable = true;
        };
        clock = {
          enable = true;
        };
        launcher = {
          enable = true;
        };
        media = {
          enable = true;
        };
        microphone = {
          enable = true;
        };
        network = {
          enable = true;
        };
        power = {
          enable = true;
        };
      };
      version = 2;
    };
  };
}
