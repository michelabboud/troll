class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.4.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "ee61ac2411ffa42fb8ddc1f1224781a6c0387da696f5ed45d80d3a65b6dfe287"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "006e72cfe499c2b06bf95c16befc822072822c210da4e8dbd3f9886a679d8799"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-linux.tar.gz"
      sha256 "0c8bc96c78cfa1b3492f78ff7c7c8abad337d605287266f22e812e8880cb83ad"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "d3d17d89332eb594bdd69e066a8aa30d7df781fc23387cfbca2fef34387cdfee"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
