{
  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst";
  };

  outputs =
    { self, nixpkgs, ... }:
    let
      inherit (nixpkgs.lib) genAttrs;
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      pkgsFor = system: nixpkgs.legacyPackages.${system};
      eachSystem = f: genAttrs systems (system: f (pkgsFor system));
      rev = self.shortRev or self.dirtyShortRev or "dirty";
    in
    {
      packages = eachSystem (
        pkgs:
        let
          nup = pkgs.callPackage ./package.nix { inherit rev; };
        in
        {
          inherit nup;
          default = nup;
        }
      );

      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            pkg-config
            cargo
            clippy
            rust-analyzer
            rustc
            (rustfmt.override { asNightly = true; })
            bacon
          ];
        };
      });
    };
}
