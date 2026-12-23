# Start the daemon once, then call "ses toggle audio" from the compositor.
{ ... }:
{
  enable = true;
  settings = builtins.fromTOML (builtins.readFile ../standalone.toml);
}
