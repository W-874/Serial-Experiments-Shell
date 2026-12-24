{
  inputs = {
    ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";
    nixpkgs.follows = "ses/nixpkgs";
  };

  outputs = { nixpkgs, ses, ... }: {
    nixosConfigurations.demo = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        # A disposable evaluation host. Keep your own hardware and state version.
        "${nixpkgs}/nixos/modules/virtualisation/qemu-vm.nix"
        { system.stateVersion = "26.11"; }

        ses.nixosModules.default
        { programs.ses.enable = true; }
      ];
    };
  };
}
