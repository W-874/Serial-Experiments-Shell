# Start the daemon once, then call "ses toggle audio" from the compositor.
{
  ses ? {
    presets = import ../../nix/presets.nix;
  },
  ...
}:
{
  enable = true;
  settings = ses.presets.standalone;
}
