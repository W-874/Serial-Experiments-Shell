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
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      inherit (pkgs) lib;
      choose =
        useSes:
        home-manager.lib.homeManagerConfiguration {
          inherit pkgs;
          modules = [
            ses.homeManagerModules.default
            {
              home.username = "demo";
              home.homeDirectory = "/home/demo";
              home.stateVersion = "26.11";

              programs.ses = lib.mkIf useSes {
                enable = true;
                systemd.enable = true;
                settings = ses.presets.daily;
              };

              # Keep all fallback policy here. Use the unit shipped by Dux Shell.
              home.packages = lib.optional (!useSes) pkgs.dux-shell;
              xdg.configFile = lib.mkIf (!useSes) (
                let
                  unit.source = "${pkgs.dux-shell}/lib/systemd/user/dms.service";
                in
                {
                  "systemd/user/dms.service" = unit;
                  "systemd/user/graphical-session.target.wants/dms.service" = unit;
                }
              );
            }
          ];
        };
    in
    {
      homeConfigurations = {
        ses = choose true;
        dms = choose false;
      };
    };
}
