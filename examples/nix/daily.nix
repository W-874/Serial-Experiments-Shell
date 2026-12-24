# Value for programs.ses. Use only in a session that has chosen SES as its shell.
{
  pkgs,
  ses ? {
    presets = import ../../nix/presets.nix;
  },
  ...
}:
{
  enable = true;
  systemd.enable = true;
  fontPackages = with pkgs; [
    jetbrains-mono
    nerd-fonts.jetbrains-mono
    noto-fonts-cjk-sans
  ];
  extraPackages = [ pkgs.foot ];
  settings = pkgs.lib.recursiveUpdate ses.presets.daily {
    theme.preset = "catppuccin-mocha";
    compositor.adapter = "auto";
    modules.launcher.terminal = [
      "foot"
      "--"
    ];
    modules.clipboard.shortNumberFilter = "strict";
  };
}
