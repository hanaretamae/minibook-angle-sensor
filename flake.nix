{
  description = "Hinge-angle / tablet-mode detection daemon for the Chuwi MiniBook X";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst";

  outputs =
    { self, nixpkgs }:
    let
      # MiniBook X は x86_64 だけ
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      package = pkgs.callPackage ./nix/package.nix { };

      # ビルド済みの依存を使い、cargo のサブコマンドだけを実行する検査
      cargoCheck =
        name: nativeBuildInputs: command:
        package.overrideAttrs (old: {
          pname = "${old.pname}-${name}";
          nativeBuildInputs = old.nativeBuildInputs ++ nativeBuildInputs;
          buildPhase = ''
            runHook preBuild
            ${command}
            runHook postBuild
          '';
          doCheck = false;
          installPhase = "touch $out";
          dontFixup = true;
        });
    in
    {
      packages.${system} = {
        default = package;
        minibook-angle-sensor = package;
      };

      overlays.default = final: _prev: {
        minibook-angle-sensor = final.callPackage ./nix/package.nix { };
      };

      nixosModules.default = import ./nix/module.nix self;

      checks.${system} = {
        # ビルドと cargo test
        inherit package;
        clippy = cargoCheck "clippy" [ pkgs.clippy ] "cargo clippy --all-targets --offline -- -D warnings";
        rustfmt = cargoCheck "rustfmt" [ pkgs.rustfmt ] "cargo fmt --check";
        # 依存のライセンスと取得元 (deny.toml)
        deny = cargoCheck "deny" [ pkgs.cargo-deny ] "cargo deny --offline check licenses bans sources";
        # acpi/ltsm.asl を iasl でコンパイルし直し、cargo test が比べる acpi/ltsm{0,1}.aml と
        # 本体 (ヘッダーの 36 バイトより後ろ) が同じかを確かめる
        ssdt = pkgs.runCommand "ssdt-check" { nativeBuildInputs = [ pkgs.acpica-tools ]; } ''
          for arg in 0 1; do
            sed "s/LTSMARG/LTSM$arg/; s/(ARG)/($arg)/" ${./acpi/ltsm.asl} > ltsm$arg.asl
            iasl -p ltsm$arg ltsm$arg.asl
            cmp <(tail -c +37 ltsm$arg.aml) <(tail -c +37 ${./acpi}/ltsm$arg.aml)
          done
          touch $out
        '';
        nixfmt = pkgs.runCommand "nixfmt-check" { nativeBuildInputs = [ pkgs.nixfmt ]; } ''
          nixfmt --check ${./flake.nix} ${./nix}/*.nix
          touch $out
        '';
      };

      formatter.${system} = pkgs.nixfmt-tree;

      devShells.${system}.default = pkgs.mkShell {
        inputsFrom = [ package ];
        packages = [
          pkgs.cargo-audit
          pkgs.cargo-deny
          pkgs.clippy
          pkgs.rust-analyzer
          pkgs.rustfmt
        ];
      };
    };
}
