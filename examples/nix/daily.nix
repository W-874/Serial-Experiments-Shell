# Use only in a session that has chosen SES as its shell.
{ pkgs, ... }:
let
  base = builtins.fromTOML (builtins.readFile ../daily.toml);
in
{
  enable = true;
  systemd.enable = true;
  fontPackages = with pkgs; [
    jetbrains-mono
    nerd-fonts.jetbrains-mono
    noto-fonts-cjk-sans
  ];
  extraPackages = [ pkgs.foot ];
  settings = base // {
    # Drop the legacy direct color overrides when switching presets.
    theme = (builtins.removeAttrs base.theme [ "background" "accent" ]) // {
      preset = "catppuccin-mocha";
    };
    compositor.adapter = "auto";
    launcher = base.launcher // { terminal = [ "foot" "--" ]; };
    clipboard = base.clipboard // { shortNumberFilter = "strict"; };
  };
}
