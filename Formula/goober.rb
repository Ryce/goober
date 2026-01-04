# This file goes in your homebrew-tap repository
# Repository: https://github.com/ryce/homebrew-tap
#
# After creating a release, update the version and sha256 values below

class Goober < Formula
  desc "CLI tool that detects and removes dead code from JS/TS codebases"
  homepage "https://github.com/ryce/goober"
  version "0.1.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/ryce/goober/releases/download/v#{version}/goober-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_ACTUAL_SHA256_FOR_ARM64"
    else
      url "https://github.com/ryce/goober/releases/download/v#{version}/goober-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_ACTUAL_SHA256_FOR_X86_64"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/ryce/goober/releases/download/v#{version}/goober-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_ACTUAL_SHA256_FOR_LINUX_ARM64"
    else
      url "https://github.com/ryce/goober/releases/download/v#{version}/goober-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_ACTUAL_SHA256_FOR_LINUX_X86_64"
    end
  end

  def install
    bin.install "goober"
  end

  test do
    assert_match "goober", shell_output("#{bin}/goober --version")
  end
end
