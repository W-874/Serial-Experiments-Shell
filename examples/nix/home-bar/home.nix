{ pkgs, ses, ... }:
{
  # Manage the config and fonts. The compositor or user starts SES.
  programs.ses = import "${ses}/examples/nix/bar.nix" { inherit pkgs; };
}
