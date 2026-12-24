{
  inputs = {
    ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";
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
    let
      mkHome =
        system: overrides:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          shared = ses.presets.clock // {
            services.readOnly = true;
          };
        in
        home-manager.lib.homeManagerConfiguration {
          inherit pkgs;
          modules = [
            ses.homeManagerModules.default
            {
              home.username = "demo";
              home.homeDirectory = "/home/demo";
              home.stateVersion = "26.11";
              programs.ses = {
                enable = true;
                fontPackages = with pkgs; [
                  jetbrains-mono
                  nerd-fonts.jetbrains-mono
                  noto-fonts-cjk-sans
                ];
                # Preserve the clock. Each host replaces only the lists it sets.
                settings = pkgs.lib.recursiveUpdate shared overrides;
              };
            }
          ];
        };
    in
    {
      homeConfigurations = {
        laptop = mkHome "x86_64-linux" {
          layout.right = [
            "audio"
            "battery"
          ];
          outputs."eDP-1".layout.height = 30;
        };
        workstation = mkHome "x86_64-linux" {
          layout.right = [ "audio" ];
          modules.battery.enable = false;
          outputs."HDMI-A-1".enable = false;
        };
      };
    };
}
