class Troll < Formula
  desc "Port manager for one machine: claims, expiring leases, live listeners, web console, and MCP"
  homepage "https://github.com/michelabboud/troll"
  version "0.4.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-macos.tar.gz"
      sha256 "54f4cc8b393f4787ac71e0dad11790a984d215101b9f33508012c11b1423c0c6"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-macos.tar.gz"
      sha256 "a798d8718c9fdd315f30e97699b3bd939d9c2302ba0ea15b87203dad7c9c7748"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-aarch64-linux.tar.gz"
      sha256 "794a13152026c01edadcf6bec3c0f74ea6b847eaf8896c9ee2a168292b34086e"
    end
    on_intel do
      url "https://github.com/michelabboud/troll/releases/download/v#{version}/troll-v#{version}-x86_64-linux.tar.gz"
      sha256 "4034dcfa4363c070a87d5071be47c4bbbbb346b3f1c345e839ac579e10adb7db"
    end
  end

  def install
    bin.install "troll"
  end

  test do
    assert_match "troll #{version}", shell_output("#{bin}/troll --version")
  end
end
