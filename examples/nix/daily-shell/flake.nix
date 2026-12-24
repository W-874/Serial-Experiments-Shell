{
  inputs = {
    ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";
    nixpkgs.follows = "ses/nixpkgs";
    home-manager.url = "github:nix-community/home-manager/9119e111003c5f7bacaf5c51e554f93d8c32f1f1";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    inputs@{
      nixpkgs,
      home-manager,
      ses,
      ...
    }:
    {
      nixosConfigurations.demo = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          # These VM and account settings are only for evaluating a complete example.
          "${nixpkgs}/nixos/modules/virtualisation/qemu-vm.nix"
          {
            system.stateVersion = "26.11";
            users.users.demo.isNormalUser = true;
          }

          home-manager.nixosModules.home-manager
          {
            home-manager.useGlobalPkgs = true;
            home-manager.useUserPackages = true;
            home-manager.extraSpecialArgs = { inherit inputs; };
            home-manager.users.demo = {
              imports = [
                ses.homeManagerModules.default
                ./ses.nix
              ];
              home.stateVersion = "26.11";
            };
          }
        ];
      };
    };
}
