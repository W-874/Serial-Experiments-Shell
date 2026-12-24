{ ... }:

{
  programs.ses = {
    enable = true;
    settings = {
      layout = {
        center = [ "clock" ];
        left = [ "workspaces" ];
        right = [ "audio" "battery" ];
      };
      version = 2;
    };
  };
}
