# Home Manager. Supply inputs through extraSpecialArgs.
{ inputs, ... }:
{
  imports = [ inputs.ses.homeManagerModules.default ];
  programs.ses = {
    lock.enable = true;
    settings = {
      version = 2;
      theme.preset = "ses";
      modules.wallpaper.enable = true;
      authentication = {
        clock = {
          format = "%H:%M";
          size = 96;
        };
        input = {
          timeout = 30;
          alwaysVisible = false;
        };
        wallpaper = {
          blur = 32;
          dim = 0.35;
        };
      };
    };
  };
}
