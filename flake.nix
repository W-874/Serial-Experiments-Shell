{
  description = "Serial Experiments Shell — Phase 1";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs = { nixpkgs, ... }:
    let
      perSystem = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ];
      packagesFor = system: nixpkgs.legacyPackages.${system};
      fonts = pkgs: {
        SES_FONT = "${pkgs.jetbrains-mono}/share/fonts/truetype/JetBrainsMono-Regular.ttf";
        SES_CJK_FONT = "${pkgs.noto-fonts-cjk-sans}/share/fonts/opentype/noto-cjk/NotoSansCJK-VF.otf.ttc";
        SES_ICON_FONT = "${pkgs.nerd-fonts.symbols-only}/share/fonts/truetype/NerdFonts/Symbols/SymbolsNerdFont-Regular.ttf";
      };
    in {
      devShells = perSystem (system:
        let pkgs = packagesFor system; in {
          default = pkgs.mkShell (fonts pkgs // {
            packages = with pkgs; [ rustc cargo rustfmt clippy pkg-config fontconfig ];
            buildInputs = [ pkgs.libxkbcommon ];
          });
        });
      packages = perSystem (system:
        let
          pkgs = packagesFor system;
          inherit (pkgs) lib;
        in {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "ses";
            version = "0.1.0";
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml ./Cargo.lock ./src ./crates ./fixtures ./example.toml ./tests
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            nativeBuildInputs = with pkgs; [ pkg-config makeWrapper ];
            buildInputs = [ pkgs.libxkbcommon ];
            env = fonts pkgs;
            postInstall = ''
              wrapProgram "$out/bin/ses" \
                --prefix PATH : ${lib.makeBinPath [ pkgs.fontconfig ]} \
                ${lib.concatStringsSep " " (lib.mapAttrsToList (k: v: "--set-default ${k} ${v}") (fonts pkgs))}
            '';
          };
        });
    };
}
