{ ... }:

{
  programs.ses = {
    enable = true;
    settings = {
      layout = {
        center = [ "clock" ];
        left = [ "workspaces" ];
        right = [ "battery" ];
      };
      version = 2;
    };
  };
}
