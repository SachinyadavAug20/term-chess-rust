{
  description = "termchess — terminal-native online chess";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }: let
    systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
    forAll = f: nixpkgs.lib.genAttrs systems (s: f nixpkgs.legacyPackages.${s});
  in {
    packages = forAll (pkgs: {
      default = pkgs.rustPlatform.buildRustPackage {
        pname = "termchess";
        version = "0.1.0";
        src = ./.;
        cargoLock.lockFile = ./client/Cargo.lock;
        buildAndTestSubdir = "client";
        nativeBuildInputs = [ pkgs.pkgconfig ];
        cargoHash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        meta = {
          description = "Terminal-native online chess";
          mainProgram = "termchess";
          license = pkgs.lib.licenses.mit;
          homepage = "https://github.com/termchess/chess";
        };
      };
    });
    devShells = forAll (pkgs: {
      default = pkgs.mkShell {
        inputsFrom = [ self.packages.${pkgs.system}.default ];
        buildInputs = [ pkgs.cargo pkgs.rustc pkgs.clippy ];
      };
    });
  };
}
