class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.3.2"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "cf6762a920f3be6e8cd3625f69f7e9e5b9a1e0e561916becf92cf41656ed1804"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "4b528c16563e86003c4a5ff1856b11666149dc1282d206b8f9a28dc53a54dba0"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "09de828f47e3c87d9f27252eb908b5973aec6d2431685902f5f5dd7115c58f39"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
