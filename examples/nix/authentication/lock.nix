# NixOS. Supply inputs through specialArgs.
{ inputs, ... }:
{
  imports = [ inputs.ses.nixosModules.default ];
  programs.ses.lock.enable = true;
}
