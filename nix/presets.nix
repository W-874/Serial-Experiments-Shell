# Read the same versioned documents embedded in the CLI without building SES.
let
  read = file: builtins.fromTOML (builtins.readFile file);
in
{
  default = read ../examples/configs/defaults.toml;
  minimal = read ../examples/configs/minimal.toml;
  clock = read ../examples/configs/clock.toml;
  standalone = read ../examples/standalone.toml;
  daily = read ../examples/daily.toml;
  lowMemory = read ../examples/configs/low-memory.toml;
  multiMonitor = read ../examples/configs/displays.toml;
}
