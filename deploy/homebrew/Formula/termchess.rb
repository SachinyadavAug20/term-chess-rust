class Termchess < Formula
  desc "Terminal-native online chess for developers"
  homepage "https://github.com/termchess/chess"
  url "https://github.com/termchess/chess/releases/download/v0.1.0/termchess-0.1.0-x86_64-apple-darwin.tar.gz"
  sha256 "PLACEHOLDER_SHA256"
  license "MIT"

  depends_on :macos

  def install
    bin.install "termchess"
  end

  test do
    system "#{bin}/termchess", "--version"
  end
end
