{ inputs, ... }:
{
  programs.ses = {
    enable = true;
    settings = inputs.ses.presets.lowMemory;
  };
}
