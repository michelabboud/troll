class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.9.3"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "e9705cc84d305c50e2136060887fc307e39b63f2f3cb92ab0ae891d2502eeba2"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "0f20f5733eedf2bf7e2be8b2487ba8501d3519f05d124a2e3bc457667539837a"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-linux.tar.gz"
      sha256 "3b1d154a666cb19005b5fd8716ea0a725808d14c160cfa2d6d09300c45cbc556"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "ec7d009f851d9c29e3267eaa2b7b4af723ad677bdcea2f2761564f5a50d02ea8"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
