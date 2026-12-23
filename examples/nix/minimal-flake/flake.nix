{
  inputs.ses.url = "github:W-874/Serial-Experiments-Shell/v0.1.0";

  outputs = { ses, ... }: {
    # Re-export both Linux architectures under the usual .#default name.
    packages = ses.packages;
  };
}
