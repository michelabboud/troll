class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.7.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "8f4828f594c942366ddbb437250399d7c67ae22ec727c26806d70380ed17a9fb"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "1fc2bdbcca38f838ae82304a3551464cd893dd718bd68b9816f01a28434339d4"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-linux.tar.gz"
      sha256 "e7eb4eccb43cc5f349805cda3953b065daa2f64662b4eaabeb313afb6230692f"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "a02deb6b6550fbd994c5ff649eba5f1e91a9280fe5cf89cba148a45c0b72a217"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
