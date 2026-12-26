"""Exercise the POSIX installer's publication boundary without network access."""

import hashlib
import os
from pathlib import Path
import platform
import subprocess
import tarfile
from tempfile import TemporaryDirectory
import unittest


@unittest.skipUnless(platform.system() in ("Darwin", "Linux"), "POSIX installer")
class InstallerTests(unittest.TestCase):
    def test_rejected_binary_preserves_install(self):
        arch = {"arm64": "aarch64", "amd64": "x86_64"}.get(
            platform.machine(), platform.machine()
        )
        system = "macos" if platform.system() == "Darwin" else "linux"
        script = Path(__file__).with_name("install.sh").resolve()
        with TemporaryDirectory() as directory:
            root = Path(directory)
            archive = root / f"troll-v1.2.3-{arch}-{system}.tar.gz"
            curl = root / "curl"
            curl.write_text('#!/bin/sh\ncp "${2##*/}" "$4"\n')
            curl.chmod(0o755)
            install = root / "bin"
            install.mkdir()
            dest = install / "troll"
            dest.write_text("previous installation")
            for command in ("exit 1", "echo troll 1.2.2", "echo troll 1.2.3"):
                with self.subTest(command=command):
                    binary = root / "troll"
                    binary.write_text("#!/bin/sh\n" + command + "\n")
                    with tarfile.open(archive, "w:gz") as tar:
                        tar.add(binary, arcname="troll")
                    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
                    (root / "SHA256SUMS.txt").write_text(f"{digest}  {archive.name}\n")
                    result = subprocess.run(
                        ["sh", script], cwd=root, capture_output=True, text=True, timeout=15,
                        env={**os.environ, "PATH": f"{root}:{os.environ['PATH']}",
                             "TROLL_VERSION": "v1.2.3", "TROLL_INSTALL_DIR": str(install)},
                    )
                    if command == "echo troll 1.2.3":
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertEqual(dest.read_bytes(), binary.read_bytes())
                    else:
                        self.assertNotEqual(result.returncode, 0)
                        self.assertNotIn("Installed ", result.stdout)
                        self.assertEqual(dest.read_text(), "previous installation")
                    self.assertEqual(list(install.iterdir()), [dest])


if __name__ == "__main__":
    unittest.main()
