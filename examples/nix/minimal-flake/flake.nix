{
  inputs.ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";

  outputs = { ses, ... }: {
    # Re-export both Linux architectures under the usual .#default name.
    packages = ses.packages;
  };
}
