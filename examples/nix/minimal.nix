# Value for programs.ses. Keep systemd opt-in for an existing desktop.
{ ... }:
{
  enable = true;
  settings = {
    bar = {
      left = [ ];
      center = [ "clock" ];
      right = [ ];
    };
    modules = {
      media = false;
      calendar = false;
    };
  };
}
