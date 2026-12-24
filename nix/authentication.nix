{ self }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  packages = self.packages.${pkgs.stdenv.hostPlatform.system};
  lock = config.programs.ses.lock;
  login = config.services.ses.greeter;
  inherit (lib) mkOption types;
  toml = pkgs.formats.toml { };
  appearance = toml.generate "ses-login-appearance.toml" {
    version = 2;
    inherit (login) theme authentication;
  };
  policy = toml.generate "ses-login.toml" (
    {
      inherit (login)
        sessions
        defaultSession
        rememberSession
        rememberUser
        discover
        ;
      appearance = toString appearance;
    }
    // lib.optionalAttrs (login.wallpaper != null) { wallpaper = login.wallpaper; }
  );
  command = pkgs.writeShellScript "ses-login" ''
    export PATH=${
      lib.makeBinPath [
        pkgs.fontconfig
        pkgs.coreutils
      ]
    }:/run/current-system/sw/bin
    exec ${lib.getExe pkgs.cage} -- ${lib.getExe' login.package "ses-greeter"} --config ${policy}
  '';
in
{
  options.programs.ses.lock = {
    enable = lib.mkEnableOption "ses-lock and its PAM service";
    package = mkOption {
      type = types.package;
      default = packages.ses-lock;
    };
  };
  options.services.ses.greeter = {
    enable = lib.mkEnableOption "the SES login screen under greetd and Cage";
    package = mkOption {
      type = types.package;
      default = packages.ses-greeter;
    };
    rememberUser = mkOption {
      type = types.bool;
      default = true;
    };
    rememberSession = mkOption {
      type = types.bool;
      default = false;
    };
    discover = mkOption {
      type = types.bool;
      default = false;
      description = "Include trusted system Wayland session entries.";
    };
    defaultSession = mkOption {
      type = types.str;
      default = "niri";
    };
    sessions = mkOption {
      type = types.attrsOf (types.nonEmptyListOf types.str);
      default = {
        niri = [ "${pkgs.niri}/bin/niri-session" ];
      };
      description = "Administrator-approved session IDs and argument vectors.";
    };
    wallpaper = mkOption {
      type = types.nullOr types.str;
      default = null;
      description = "Absolute path to an intentionally public, root-owned system image.";
    };
    theme = mkOption {
      type = toml.type;
      default = { };
    };
    authentication = mkOption {
      type = toml.type;
      default = { };
    };
  };
  config = lib.mkMerge [
    (lib.mkIf lock.enable {
      security.pam.services.ses-lock = { };
      systemd.user.services.ses-lock = {
        description = "Secure Wayland session lock";
        partOf = [ "graphical-session.target" ];
        unitConfig.ConditionEnvironment = "WAYLAND_DISPLAY";
        path = [ pkgs.fontconfig ];
        serviceConfig = {
          Type = "notify";
          TimeoutStartSec = "infinity";
          ExecStart = lib.getExe' lock.package "ses-lock";
        };
      };
      environment.systemPackages = [
        lock.package
        pkgs.fontconfig
      ];
    })
    (lib.mkIf (lock.enable || login.enable) {
      fonts.packages = [ pkgs.jetbrains-mono ];
    })
    (lib.mkIf login.enable {
      assertions = [
        {
          assertion =
            !(lib.any (dm: lib.attrByPath [ "services" "displayManager" dm "enable" ] false config) [
              "sddm"
              "gdm"
              "ly"
              "cosmic-greeter"
              "lightdm"
            ])
            && !(config.services.xserver.displayManager.lightdm.enable or false);
          message = "Disable the other display manager before opting in to the SES greeter.";
        }
        {
          assertion = login.discover || builtins.hasAttr login.defaultSession login.sessions;
          message = "Add services.ses.greeter.defaultSession to sessions.";
        }
        {
          assertion = login.wallpaper == null || lib.hasPrefix "/" login.wallpaper;
          message = "The login background requires an absolute system path.";
        }
        {
          assertion =
            config.services.greetd.settings.default_session.user == "greeter"
            && config.services.greetd.settings.default_session.command == toString command;
          message = "Remove conflicting greetd default_session settings before selecting SES.";
        }
      ];
      environment.systemPackages = [ login.package ];
      environment.etc."ses/greeter.toml".source = policy;
      systemd.tmpfiles.rules = [ "d /var/lib/ses-greeter 0700 greeter greeter - -" ];
      services.greetd = {
        enable = true;
        settings.default_session = {
          command = toString command;
          user = "greeter";
        };
      };
    })
  ];
}
