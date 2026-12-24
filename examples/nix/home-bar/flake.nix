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
    let
      system = "x86_64-linux";
    in
    {
      # Use the same CLI as the module, even on a machine without Home Manager.
      packages.${system}.home-manager = home-manager.packages.${system}.default;
      homeConfigurations.demo = home-manager.lib.homeManagerConfiguration {
        pkgs = nixpkgs.legacyPackages.${system};
        extraSpecialArgs = { inherit inputs ses; };
        modules = [
          {
            home.username = "demo";
            home.homeDirectory = "/home/demo";
            home.stateVersion = "26.11";
          }
          ses.homeManagerModules.default
          ./home.nix
        ];
      };
    };
}
