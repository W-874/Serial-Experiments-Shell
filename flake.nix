{
  description = "Serial Experiments Shell — native Wayland desktop shell";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs = { self, nixpkgs, ... }:
    let
      perSystem = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ];
      packagesFor = system: nixpkgs.legacyPackages.${system};
    in {
      lib.exportTheme = import ./nix/export-theme.nix { inherit self; };
      presets = import ./nix/presets.nix;
      nixosModules = {
        default = self.nixosModules.ses;
        ses = import ./nix/nixos.nix { inherit self; };
      };
      homeManagerModules = {
        default = self.homeManagerModules.ses;
        ses = import ./nix/home-manager.nix { inherit self; };
      };
      devShells = perSystem (system:
        let
          pkgs = packagesFor system;
          base = with pkgs; [ rustc cargo rustfmt clippy pkg-config ];
          shell = packages: pkgs.mkShell {
            packages = base ++ packages;
            buildInputs = [ pkgs.libxkbcommon pkgs.dbus pkgs.libpulseaudio pkgs.pam ];
          };
        in {
          default = shell [ ];
          # Optional real configuration parsers. None of these are installed
          # with SES or needed by the regular build, daemon or offline CLI.
          theme-test = pkgs.mkShellNoCC {
            packages = with pkgs; [
              (python3.withPackages (p: [ p.pygobject3 ]))
              alacritty foot fuzzel kitty niri
            ];
            nativeBuildInputs = [ pkgs.gobject-introspection ];
            buildInputs = [ pkgs.gtk4 ];
          };
          test = (shell (with pkgs; [
            (python3.withPackages (p: [ p.pillow p.dbus-next ]))
            sway-unwrapped swaybg wtype foot grim niri wayland-utils wl-clipboard bubblewrap umockdev.bin
            dbus pulseaudio time mpv fontconfig
          ])).overrideAttrs (_: {
            SES_TEST_EGL = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
            SES_TEST_TEXT = "${pkgs.jetbrains-mono}/share/fonts/truetype/JetBrainsMono-Regular.ttf";
            SES_TEST_SYMBOLS = "${pkgs.nerd-fonts.jetbrains-mono}/share/fonts/truetype/NerdFonts/JetBrainsMono/JetBrainsMonoNerdFont-Regular.ttf";
            SES_TEST_CJK = "${pkgs.noto-fonts-cjk-sans}/share/fonts/opentype/noto-cjk/NotoSansCJK-VF.otf.ttc";
            SES_TEST_MPRIS_PLUGIN = "${pkgs.mpvScripts.mpris}/share/mpv/scripts/mpris.so";
          });
        });
      checks = perSystem (system: {
        inherit (self.packages.${system}) default;
        modules = import ./nix/check.nix { inherit self nixpkgs system; };
      });
      packages = perSystem (system:
        let
          pkgs = packagesFor system;
          inherit (pkgs) lib;
        in {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "ses";
            version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
            meta = {
              description = "Modular Wayland bar and desktop panels";
              homepage = "https://github.com/W-874/Serial-Experiments-Shell";
              license = lib.licenses.gpl3Plus;
              platforms = [ "x86_64-linux" "aarch64-linux" ];
              mainProgram = "ses";
            };
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml ./Cargo.lock ./LICENSE ./THIRD_PARTY_NOTICES.md
                ./src ./crates ./fixtures ./example.toml ./examples ./tests
                # The parser test compares every accepted path with both field tables.
                ./manual/configuration/fields.md ./manual/configuration/fields.zh-CN.md
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = [ pkgs.libxkbcommon pkgs.dbus pkgs.libpulseaudio pkgs.pam ];
            # Font-dependent tests run explicitly on the developer's system.
            # Neither the pure build nor the installed package selects fonts.
            cargoTestFlags = [
              "-p" "ses" "-p" "ses-components" "--lib" "--test" "interaction" "--test" "modules" "--test" "public_components" "--test" "resources" "--test" "services" "--test" "declarative"
              "--test" "config_reference" "--test" "themes" "--test" "theme_cli"
            ];
          };
        });
    };
}
