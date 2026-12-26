class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.6.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "141f13c7a726dba1a6dea0b4293317bb751b9517d9bd7548456076d246fd2b12"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "770ca5f5bdd2645971e065091638e4e7a3a10324e79c4cc1a4394a92335ca539"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-linux.tar.gz"
      sha256 "b87e23ee55324736e933ca28846f054b3fbbc06d4342fd88b25cbb7c0766b2a3"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "766d2d62b4606b2bd45ec7b2448445ac4d8a8507166b3f97923ad948700e64a6"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
