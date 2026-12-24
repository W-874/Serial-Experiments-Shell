{
  self,
  nixpkgs,
  system,
  homeManager ? null,
}:

let
  pkgs = nixpkgs.legacyPackages.${system};
  inherit (pkgs) lib;
  sesPackage = self.packages.${system}.default;
  exe = lib.getExe' sesPackage "ses";

  # Exercise the public TOML examples, merged options, paths and typed values.
  full = builtins.fromTOML (builtins.readFile ../examples/full.toml);
  monitors = builtins.fromTOML (builtins.readFile ../examples/multi-output.toml);
  settings = lib.recursiveUpdate (lib.recursiveUpdate full monitors) {
    modules = {
      tray = {
        enable = true;
        maxItems = 4;
      };
      clipboard.enable = false;
      wallpaper = {
        enable = true;
        mode = "solid";
        color = "#000000";
      };
      osd = {
        enable = true;
        output = "active";
        position = "bottom";
        timeoutMs = 1500;
      };
      audio.volumeLimit = 70;
      launcher = {
        terminal = [
          "foot"
          "--"
        ];
        history = false;
      };
    };
    outputs."DP-1".modules = {
      wallpaper = {
        mode = "fit";
        image = ../tests/fixtures/screenshots/panels/hub.png;
      };
      osd = {
        position = "top-left";
        margin = 30;
      };
    };
    services.readOnly = true;
    extensions.nearby = {
      enable = true;
      snapshot = ../fixtures/nearby.json;
    };
  };
  enabled = {
    inherit settings;
    enable = true;
    systemd = {
      enable = true;
      target = "test-session.target";
    };
    fontPackages = [ pkgs.jetbrains-mono ];
    extraPackages = [ pkgs.foot ];
  };

  # Only the Home Manager interfaces we use. No Home Manager input, user
  # profile or activation script is needed for the repository's flake check.
  hmInterface = {
    options = with lib.types; {
      home.packages = lib.mkOption {
        type = listOf package;
        default = [ ];
      };
      fonts.fontconfig.enable = lib.mkEnableOption "profile fonts";
      xdg.configFile = lib.mkOption {
        type = attrsOf (submodule {
          options.source = lib.mkOption { type = path; };
        });
        default = { };
      };
      systemd.user.services = lib.mkOption {
        type = attrsOf (attrsOf (attrsOf (either str (listOf (either str package)))));
        default = { };
      };
    };
  };
  home =
    opts:
    let
      modules = [
        self.homeManagerModules.default
        { programs.ses = opts; }
      ];
    in
    if homeManager == null then
      (lib.evalModules {
        specialArgs = { inherit pkgs; };
        modules = [ hmInterface ] ++ modules;
      }).config
    else
      (homeManager.lib.homeManagerConfiguration {
        inherit pkgs;
        modules = modules ++ [
          {
            home = {
              username = "ses-example";
              homeDirectory = "/home/ses-example";
              stateVersion = "26.11";
            };
          }
        ];
      }).config;
  os =
    opts:
    (nixpkgs.lib.nixosSystem {
      inherit system;
      modules = [
        self.nixosModules.default
        {
          system.stateVersion = "26.11";
          programs.ses = opts;
        }
      ];
    }).config;

  disabled = home (enabled // { enable = false; });
  manual = home { enable = true; };
  standalone = os { enable = true; };
  runtime = home {
    enable = true;
    settings = {
      version = 2;
      layout.center = [ "clock" ];
      modules.wallpaper.image = "/mnt/pictures/wallpaper.jpg";
      outputs."DP-2".modules.wallpaper.image = ../tests/fixtures/screenshots/panels/hub.png;
      outputs."DP-3".modules.wallpaper.image = "${../tests/fixtures/screenshots/panels/hub.png}";
    };
  };
  importFile = home {
    enable = true;
    configFile = ../examples/daily.toml;
  };
  empty = home {
    enable = true;
    settings = { };
  };
  autoStartOnly = {
    enable = true;
    systemd.enable = true;
  };
  noFile = home autoStartOnly;
  systemNoFile = os autoStartOnly;
  conflicts =
    builtins.tryEval
      (home {
        enable = true;
        settings = { };
        configFile = ../examples/daily.toml;
      }).xdg.configFile."ses/config.toml".source.drvPath;
  daily = home {
    enable = true;
    settings = self.presets.daily;
  };
  dailyFile = daily.xdg.configFile."ses/config.toml".source;
  presetFile =
    settings:
    (home {
      enable = true;
      inherit settings;
    }).xdg.configFile."ses/config.toml".source;
  # Lists are replaced as a unit, including an explicitly empty region.
  overrides = lib.recursiveUpdate self.presets.daily {
    layout = {
      height = 26;
      center = [ "workspaces" ];
      right = lib.optionals false [ "audio" ];
    };
    modules = lib.optionalAttrs true { bluetooth.enable = false; };
  };
  # Both module front ends must produce the same checked file and respect
  # the profile's opt-in service setting. Do not start a user session.
  profile =
    path:
    let
      opts = import path {
        inherit pkgs;
        ses = self;
      };
      hm = home opts;
      systemConfig = os opts;
      source = hm.xdg.configFile."ses/config.toml".source;
      autoStart = opts.systemd.enable or false;
    in
    assert toString source == toString systemConfig.environment.etc."xdg/ses/config.toml".source;
    assert (hm.systemd.user.services ? ses) == autoStart;
    assert (systemConfig.systemd.user.services ? ses) == autoStart;
    source;
  bar = profile ../examples/nix/bar.nix;
  minimum = profile ../examples/nix/minimal.nix;
  panels = profile ../examples/nix/panels.nix;
  themed = profile ../examples/nix/daily.nix;
  exportTheme =
    args:
    self.lib.exportTheme (
      {
        inherit pkgs;
        configFile = themed;
      }
      // args
    );
  palette = exportTheme { };
  css = exportTheme { format = "css"; };
  foot = exportTheme { template = ../examples/themes/foot.ini.tmpl; };
  # Exercise both decisions without emulators or a second toolchain.
  cannotExecute = pkgs // {
    stdenv = pkgs.stdenv // {
      buildPlatform.canExecute = _: false;
    };
  };
  cross = import ./common.nix {
    inherit self lib;
    pkgs = cannotExecute;
    cfg = enabled // {
      package = throw "attempt to use target SES during cross validation";
    };
  };
  crossExport = builtins.tryEval (
    self.lib.exportTheme {
      pkgs = cannotExecute;
      configFile = cross.configFile;
    }
  );
  user = home enabled;
  machine = os enabled;
  file = user.xdg.configFile."ses/config.toml".source;
  runner = "SES_SYSTEMD_RUN=${lib.getExe' pkgs.systemd "systemd-run"}";
  userUnit = user.systemd.user.services.ses;
  machineUnit = machine.systemd.user.services.ses;
in
assert cross.configFile.drvPath == ((pkgs.formats.toml { }).generate "ses.toml" settings).drvPath;
assert !crossExport.success;
assert !(lib.elem sesPackage disabled.home.packages);
assert !(disabled.xdg.configFile ? "ses/config.toml");
assert !(disabled.systemd.user.services ? ses);
assert !(manual.xdg.configFile ? "ses/config.toml");
assert empty.xdg.configFile ? "ses/config.toml";
assert !conflicts.success;
assert !(noFile.xdg.configFile ? "ses/config.toml");
assert !(systemNoFile.environment.etc ? "xdg/ses/config.toml");
assert !(systemNoFile.systemd.user.services.ses.unitConfig ? ConditionPathExists);
assert systemNoFile.systemd.user.services.ses.serviceConfig.ExecStart == "${exe} daemon";
assert
  builtins.attrNames self.presets == [
    "clock"
    "daily"
    "default"
    "lowMemory"
    "minimal"
    "multiMonitor"
    "standalone"
  ];
assert lib.all (preset: preset.version == 2) (builtins.attrValues self.presets);
assert overrides.layout.right == [ ] && overrides.layout.center == [ "workspaces" ];
assert overrides.layout.left == self.presets.daily.layout.left;
assert overrides.modules.wallpaper == self.presets.daily.modules.wallpaper;
assert !overrides.modules.bluetooth.enable;
assert lib.toList noFile.systemd.user.services.ses.Service.ExecStart == [ "${exe} daemon" ];
assert !(manual.systemd.user.services ? ses);
assert !(standalone.systemd.user.services ? ses);
assert !(standalone.environment.etc ? "xdg/ses/config.toml");
assert !machine.networking.networkmanager.enable && !machine.hardware.bluetooth.enable;
assert !machine.services.upower.enable;
assert lib.elem sesPackage user.home.packages && lib.elem pkgs.foot user.home.packages;
assert lib.elem pkgs.jetbrains-mono user.home.packages && user.fonts.fontconfig.enable;
assert
  lib.filter (lib.hasPrefix "ses/") (builtins.attrNames user.xdg.configFile) == [
    "ses/config.toml"
  ];
assert toString file == toString machine.environment.etc."xdg/ses/config.toml".source;
assert map toString userUnit.Unit.X-Reload-Triggers == [ (toString file) ];
assert lib.toList userUnit.Service.ExecStart == [ "${exe} daemon --config %E/ses/config.toml" ];
assert machineUnit.serviceConfig.ExecStart == "${exe} daemon --config /etc/xdg/ses/config.toml";
assert machineUnit.unitConfig.ConditionPathExists == "!%E/ses/config.toml";
assert userUnit.Install.WantedBy == [ enabled.systemd.target ];
assert machineUnit.partOf == userUnit.Install.WantedBy;
assert userUnit.Service.KillMode == "control-group";
assert machineUnit.serviceConfig.KillMode == userUnit.Service.KillMode;
assert lib.elem runner (lib.toList userUnit.Service.Environment);
assert lib.elem runner (lib.toList machineUnit.serviceConfig.Environment);
assert userUnit.Service.ExecReload == "${exe} reload";
assert machineUnit.serviceConfig.ExecReload == userUnit.Service.ExecReload;
pkgs.runCommand "ses-nix-modules"
  {
    expected = builtins.toJSON settings;
    presetFiles = builtins.toJSON (builtins.mapAttrs (_: presetFile) self.presets);
    overrideFile = presetFile overrides;
    ses = exe;
    nativeBuildInputs = [ pkgs.python3 ];
  }
  ''
    grep -F /mnt/pictures/wallpaper.jpg ${runtime.xdg.configFile."ses/config.toml".source}
    grep -F /nix/store/ ${runtime.xdg.configFile."ses/config.toml".source}
    cmp ${importFile.xdg.configFile."ses/config.toml".source} ${../examples/daily.toml}
    ${exe} check-config --schema-only --config ${empty.xdg.configFile."ses/config.toml".source}
    ${exe} check-config --config ${file}
    ${exe} check-config --config ${dailyFile}
    for profile in ${bar} ${minimum} ${panels} ${themed}; do
      ${exe} check-config --config "$profile"
    done
    ${exe} theme export --config ${themed} > actual.json
    cmp actual.json ${palette}
    grep -F 'catppuccin-mocha' ${palette}
    grep -F -- '--ses-accent:' ${css}
    grep -F '[colors-dark]' ${foot}
    if grep -F '{{' ${foot}; then exit 1; fi
    python3 -I - ${file} ${dailyFile} ${../examples/daily.toml} <<'PY'
    import json, os, subprocess, sys, tomllib
    def read(path):
        with open(path, "rb") as stream:
            return tomllib.load(stream)
    def run(*args):
        return subprocess.check_output([os.environ["ses"], "config", *args], text=True)
    for name, path in json.loads(os.environ["presetFiles"]).items():
        args = ("defaults", "--preset", name, "--format")
        settings = read(path)
        source = run(*args, "toml")
        assert settings == tomllib.loads(source), name
        assert settings == json.loads(run(*args, "json")), name
        with open("cli.toml", "w") as exported:
            exported.write(source)
        effective = tomllib.loads(run("show", "--config", path))
        assert effective == tomllib.loads(run("show", "--config", "cli.toml")), name
    actual = tomllib.loads(run("show", "--config", os.environ["overrideFile"]))
    assert actual["layout"]["right"] == []
    assert actual["layout"]["center"] == ["workspaces"]
    assert not actual["modules"]["bluetooth"]["enable"]
    with open(sys.argv[1], "rb") as config:
        assert tomllib.load(config) == json.loads(os.environ["expected"])
    with open(sys.argv[2], "rb") as generated, open(sys.argv[3], "rb") as original:
        assert tomllib.load(generated) == tomllib.load(original)
    PY
    mkdir "$out"
    cp ${file} "$out/config.toml"
    cp ${dailyFile} "$out/daily.toml"
    # Preserve the generated examples for isolated runtime checks.
    mkdir "$out/profiles"
    cp ${bar} "$out/profiles/bar.toml"
    cp ${minimum} "$out/profiles/minimal.toml"
    cp ${panels} "$out/profiles/panels.toml"
    cp ${themed} "$out/profiles/daily.toml"
    ${lib.optionalString (homeManager != null) ''
      # Export the rendered test units for offline systemd-analyze verify.
      # Never install these or activate the synthetic Home Manager account.
      mkdir "$out/home" "$out/nixos"
      cp ${user.xdg.configFile."systemd/user/ses.service".source} "$out/home/ses.service"
      cp ${
        pkgs.writeText "ses-system-unit" machine.systemd.user.units."ses.service".text
      } "$out/nixos/ses.service"
    ''}
  ''
