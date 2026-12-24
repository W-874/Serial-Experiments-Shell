# Manage only the background. Change pictures with "ses wallpaper set IMAGE".
{
  programs.ses = {
    enable = true;
    settings = {
      version = 2;
      modules.wallpaper = {
        enable = true;
        mode = "fill";
        color = "#000000";
      };
    };
  };
}
