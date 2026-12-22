# Build a fragment from the same validated config that SES consumes. Nothing
# here installs files, runs an application hook or starts a session service.
{ self }:
{
  pkgs,
  configFile,
  package ? self.packages.${pkgs.stdenv.hostPlatform.system}.default,
  template ? null,
  format ? if template == null then "json" else "template",
}:
let
  inherit (pkgs) lib;
  args = [
    "--config"
    configFile
    "--format"
    format
  ]
  ++ lib.optionals (template != null) [
    "--template"
    template
  ];
in
assert lib.assertMsg (pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform)
  "SES theme export cannot execute the target binary. Use native pkgs and a matching SES package to generate the theme.";
pkgs.runCommand "ses-theme" { preferLocalBuild = true; } ''
  ${lib.getExe' package "ses"} theme export ${lib.escapeShellArgs args} > "$out"
''
