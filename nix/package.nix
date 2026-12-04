{ lib, rustPlatform }:

let
  cargo = lib.importTOML ../Cargo.toml;
in
rustPlatform.buildRustPackage {
  pname = cargo.package.name;
  inherit (cargo.package) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../deny.toml
      ../src
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  # cargo test (判定処理、引数、sysfs・udev の読み書き) はビルド時に実行される

  meta = {
    inherit (cargo.package) description;
    homepage = cargo.package.repository;
    license = lib.licenses.gpl2Plus;
    mainProgram = "angle-sensor";
    platforms = lib.platforms.linux;
  };
}
