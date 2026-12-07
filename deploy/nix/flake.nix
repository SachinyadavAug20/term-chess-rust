{
  _lib = if stdenv.isDarwin then
    if stdenv.hostPlatform.isAarch64 then
      pkgs.fetchurl {
        url = "https://github.com/termchess/chess/releases/download/v0.1.0/termchess-0.1.0-aarch64-apple-darwin.tar.gz";
        sha256 = "PLACEHOLDER_SHA256";
      }
    else
      pkgs.fetchurl {
        url = "https://github.com/termchess/chess/releases/download/v0.1.0/termchess-0.1.0-x86_64-apple-darwin.tar.gz";
        sha256 = "PLACEHOLDER_SHA256";
      }
    end
  else
    if stdenv.hostPlatform.isAarch64 then
      pkgs.fetchurl {
        url = "https://github.com/termchess/chess/releases/download/v0.1.0/termchess-0.1.0-aarch64-unknown-linux-musl.tar.gz";
        sha256 = "PLACEHOLDER_SHA256";
      }
    else
      pkgs.fetchurl {
        url = "https://github.com/termchess/chess/releases/download/v0.1.0/termchess-0.1.0-x86_64-unknown-linux-musl.tar.gz";
        sha256 = "PLACEHOLDER_SHA256";
      }
    end
  end;

in pkgs.stdenv.mkDerivation {
  pname = "termchess";
  version = "0.1.0";
  src = _lib;
  nativeBuildInputs = [ ];
  buildInputs = [ ];
  installPhase = ''
    mkdir -p $out/bin
    cp -r ./termchess* $out/bin/
    chmod +x $out/bin/termchess
  '';
  meta = with pkgs.lib; {
    homepage = "https://github.com/termchess/chess";
    description = "Terminal-native online chess for developers";
    license = licenses.mit;
    platforms = platforms.linux ++ platforms.darwin;
    maintainers = [ maintainers.termchess ];
  };
}
