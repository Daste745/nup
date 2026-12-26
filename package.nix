{
  lib,
  stdenv,
  pkg-config,
  rustPlatform,
  buildPackages,
  installShellFiles,
  rev ? "dirty",
}:
let
  inherit (lib.trivial) importTOML;
  inherit (lib.sources) cleanSource;
  inherit (lib.strings) optionalString;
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

  nativeBuildInputs = [
    pkg-config
    installShellFiles
  ];

  postInstall = optionalString (stdenv.hostPlatform.emulatorAvailable buildPackages) (
    let
      nup = "${stdenv.hostPlatform.emulator buildPackages} $out/bin/nup";
    in
    ''
      installShellCompletion --cmd nup \
        --bash    <(COMPLETE=bash ${nup}) \
        --zsh     <(COMPLETE=zsh ${nup}) \
        --fish    <(COMPLETE=fish ${nup}) \
        --nushell <(COMPLETE=nu ${nup})
    ''
  );

  meta = {
    description = "Check for updates to flake inputs";
    homepage = "https://github.com/daste745/nup";
    license = lib.licenses.gpl3Plus;
    mainProgram = "nup";
  };
}
