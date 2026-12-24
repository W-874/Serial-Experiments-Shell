# Home Manager module. Pass inputs via extraSpecialArgs and import the SES
# Home Manager module once. Disable other notification daemons and trays first.
{ inputs, ... }:
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    # Includes in-memory clipboard history. Use "ses wallpaper set IMAGE" after login.
    settings = inputs.ses.presets.daily;
  };
}
