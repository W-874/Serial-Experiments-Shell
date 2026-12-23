{
  inputs = {
    ses.url = "github:W-874/Serial-Experiments-Shell/v0.1.0";
    nixpkgs.follows = "ses/nixpkgs";
    home-manager.url = "github:nix-community/home-manager/9119e111003c5f7bacaf5c51e554f93d8c32f1f1";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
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
            home-manager.users.demo = { pkgs, ... }: {
              imports = [ ses.homeManagerModules.default ];
              home.stateVersion = "26.11";
              # Includes a user service, device controls and clipboard history.
              programs.ses = import "${ses}/examples/nix/daily.nix" { inherit pkgs; };
            };
          }
        ];
      };
    };
}
