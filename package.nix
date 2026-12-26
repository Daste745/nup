{
  lib,
  pkg-config,
  rustPlatform,
  rev ? "dirty",
}:
let
  inherit (lib.trivial) importTOML;
  inherit (lib.sources) cleanSource;
  cargoToml = importTOML ./Cargo.toml;
in
rustPlatform.buildRustPackage {
  pname = "nup";
  version = "${cargoToml.package.version}-${rev}";

  __structuredAttrs = true;
  strictDeps = true;

  # TODO)) Exclude .zed, .envrc, etc.
  src = cleanSource ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
    allowBuiltinFetchGit = true;
  };

  buildType = "release";
  doCheck = false; # No tests

  nativeBuildInputs = [ pkg-config ];

  meta = {
    description = "Check for updates to flake inputs";
    homepage = "https://github.com/daste745/nup";
    license = lib.licenses.gpl3Plus;
    mainProgram = "nup";
  };
}
