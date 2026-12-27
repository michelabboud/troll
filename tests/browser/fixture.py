"""A CLI-seeded registry and one owned troll serve process for browser tests."""

import os
import re
import subprocess
from contextlib import contextmanager
from pathlib import Path
from http.client import HTTPConnection
from functools import cached_property
from queue import Empty, Queue
from tempfile import TemporaryDirectory
from threading import Thread


REPO_ROOT = Path(__file__).resolve().parents[2]
WAIT_SECONDS = 15
LOOPBACK = "127.0.0.1"
CLAIM_PORT = 47911
CLAIM_PROJECT = "browser-sample"
CLAIM_SERVICE = "Browser sample service"
RELEASE_APP = "browser-app"
RELEASE_COMPONENT = "frontend"
SHARED_PORT = CLAIM_PORT + 1
SHARED_PROJECT = "browser-shared"
SHARED_SERVICE = "Browser shared service"
LEASE_PROJECT = "browser-lease"
STACK_PROJECT = "browser-stack"
REGISTRY_HOME = "../../registry"
CONFIG = f"registry_home = '{REGISTRY_HOME}'\n"
XDG_DIRS = {
    "XDG_CONFIG_HOME": "config",
    "XDG_STATE_HOME": "state",
    "XDG_DATA_HOME": "data",
}


class TrollFixture:
    port: int

    def __init__(self, directory: Path, binary: Path):
        self.directory = directory.resolve(strict=True)
        self.binary = binary
        self.env = {
            "HOME": str(self.directory / "home"),
            "USER": "fixture-user",
            "PATH": str(self.directory / "no-runtimes"),
            "TROLL_HOLDER": "browser-test",
            **{key: str(self.directory / name) for key, name in XDG_DIRS.items()},
        }

    @property
    def origin(self) -> str:
        return f"http://{LOOPBACK}:{self.port}"

    @property
    def config(self) -> Path:
        return Path(self.env["XDG_CONFIG_HOME"]) / "troll" / "config.toml"

    def _require_inside(self, path: Path, name: str) -> None:
        if path.is_absolute() and self.directory in path.resolve().parents:
            return
        raise RuntimeError(f"{name} must resolve inside the temporary fixture directory")

    def _validate_paths(self) -> None:
        self._require_inside(Path(self.env["HOME"]), "HOME")
        for name in XDG_DIRS:
            path = Path(self.env[name])
            self._require_inside(path, name)
            self._require_inside(path / "troll", f"{name}/troll")
        self._require_inside(self.config, "config.toml")
        self._require_inside(self.config.parent / REGISTRY_HOME, "registry_home")

    def initialize(self) -> None:
        self._validate_paths()
        self.config.parent.mkdir(parents=True, mode=0o700)
        with self.config.open("x", encoding="utf-8") as config_file:
            config_file.write(CONFIG)
        self.cli(
            "claim", str(CLAIM_PORT), "--project", CLAIM_PROJECT,
            "--service", CLAIM_SERVICE, "--bind", LOOPBACK,
        )

    def seed_release_targets(self) -> None:
        self.cli(
            "claim", str(SHARED_PORT), "--project", SHARED_PROJECT, "--service", SHARED_SERVICE,
            "--role", "service", "--used-by", CLAIM_PROJECT, "--bind", LOOPBACK,
        )
        self.cli(
            "app", "reserve", RELEASE_APP, "--components", f"{RELEASE_COMPONENT},backend",
            "--bind", LOOPBACK,
        )
        self.cli(
            "lease", "--project", LEASE_PROJECT, "--purpose", "Browser standalone lease",
            "--for", "1h", "--bind", LOOPBACK,
        )
        self.cli(
            "lease", "--project", STACK_PROJECT, "--purpose", "Browser stack lease",
            "--group", "frontend,backend", "--for", "1h", "--bind", LOOPBACK,
        )

    def registry_bytes(self) -> bytes:
        path = self.config.parent / REGISTRY_HOME / "registry.toml"
        self._require_inside(path, "registry.toml")
        return path.read_bytes()

    def command(self, *args: str) -> list[str]:
        self._validate_paths()
        if self.config.read_text(encoding="utf-8") != CONFIG:
            raise RuntimeError("fixture registry configuration changed")
        return [str(self.binary), *args]

    def cli(self, subcommand: str, *args: str) -> None:
        result = subprocess.run(
            self.command(subcommand, *args),
            cwd=self.directory,
            env=self.env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=WAIT_SECONDS,
        )
        if result.returncode:
            raise RuntimeError(f"troll {subcommand} exited with status {result.returncode}")

    @cached_property
    def dashboard_token(self) -> str:
        connection = HTTPConnection(LOOPBACK, self.port, timeout=WAIT_SECONDS)
        try:
            connection.request("GET", "/?screen=console")
            response = connection.getresponse()
            match = re.search(rb'<meta name="troll-token" content="([a-f0-9]{64})"', response.read())
            if response.status != 200 or not match:
                raise RuntimeError("missing fixture dashboard credential")
            token = match[1].decode("ascii")
            if token == self.session_token():
                raise RuntimeError("dashboard and external credentials must differ")
            return token
        finally:
            connection.close()

    def session_token(self) -> str:
        path = Path(self.env["XDG_STATE_HOME"]) / "troll" / "serve.token"
        self._require_inside(path, "serve.token")
        token = path.read_text(encoding="ascii").strip()
        if not re.fullmatch(r"[0-9a-f]{64}", token):
            raise RuntimeError("fixture service did not publish a valid token")
        return token


def _drain_stderr(stream, first_line: Queue) -> None:
    first_line.put(stream.readline(4096))
    while stream.read(8192):
        pass


def _listening_port(first_line: Queue) -> int:
    try:
        line = first_line.get(timeout=WAIT_SECONDS)
    except Empty:
        raise RuntimeError("timed out waiting for troll serve to announce its port") from None
    match = re.fullmatch(rb"troll serve listening on 127\.0\.0\.1:([0-9]{1,5})\r?\n", line)
    if match and 1 <= (port := int(match[1])) <= 65535:
        return port
    raise RuntimeError("troll serve did not announce an IPv4 loopback port")


def _stop(process: subprocess.Popen) -> None:
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=WAIT_SECONDS)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


@contextmanager
def running_troll():
    binary = Path(os.environ.get("TROLL_BIN", "target/debug/troll")).expanduser()
    binary = (REPO_ROOT / binary).resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise RuntimeError("set TROLL_BIN to a built, executable troll binary")
    with TemporaryDirectory(prefix="troll-browser-") as directory:
        fixture = TrollFixture(Path(directory), binary)
        fixture.initialize()
        with subprocess.Popen(
            fixture.command("serve", "--port", "0"),
            cwd=fixture.directory,
            env=fixture.env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        ) as process:
            first_line = Queue()
            reader = Thread(target=_drain_stderr, args=(process.stderr, first_line))
            try:
                reader.start()
                fixture.port = _listening_port(first_line)
                yield fixture
            finally:
                _stop(process)
                if reader.ident is not None:
                    reader.join()
