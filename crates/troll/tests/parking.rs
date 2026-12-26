#![cfg(target_os = "linux")]
//! Real HTTP/registry tests; every listener binds port zero and every registry
//! lives in an isolated test directory.
mod support;
use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use time::{OffsetDateTime, SignedDuration};
use troll_core::{Lease, Permanent, Protocol, Role, Store};

const WAIT: Duration = Duration::from_secs(15);
struct Fixture {
    dir: support::TempDir,
    server: Option<Child>,
    address: Option<SocketAddr>,
    token: String,
}
impl Fixture {
    fn new() -> Self {
        let dir = support::TempDir::new();
        let config = dir.path().join("config/troll");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("config.toml"),
            "registry_home = '../../registry'\n",
        )
        .unwrap();
        fs::create_dir(dir.path().join("registry")).unwrap();
        Self {
            dir,
            server: None,
            address: None,
            token: String::new(),
        }
    }
    fn store(&self) -> Store {
        Store::new(self.dir.path().join("registry"))
    }
    fn start(&mut self) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_troll"))
            .args(["serve", "--port", "0", "--json"])
            // Host runtime CLIs can initialize container storage under the fixture HOME.
            .env("PATH", self.dir.path().join("no-runtimes"))
            .env("HOME", self.dir.path().join("home"))
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("USER", "parking-fixture")
            .env("TROLL_HOLDER", "parking-fixture")
            .env_remove("TROLL_TEST_PROC_ROOT")
            .env_remove("TROLL_TEST_SERVICE_LOCK_RETRY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(child.stderr.take().unwrap());
        let (send, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let _ = send.send(line);
            }
        });
        self.server = Some(child);
        let deadline = Instant::now() + WAIT;
        loop {
            let line = lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("service startup timed out");
            if let Ok(event) = serde_json::from_str::<Value>(&line)
                && event["event"] == "listening"
            {
                self.address = Some(event["addr"].as_str().unwrap().parse().unwrap());
                break;
            }
        }
        self.token = fs::read_to_string(self.dir.path().join("state/troll/serve.token")).unwrap();
    }
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        authenticated: bool,
    ) -> (u16, Value) {
        let address = self.address.unwrap();
        let mut stream = TcpStream::connect_timeout(&address, WAIT).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        stream.set_write_timeout(Some(WAIT)).unwrap();
        let payload = body.map(|b| b.to_string()).unwrap_or_default();
        let mut request = format!(
            "{method} /api/v1{path} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
            payload.len()
        );
        if authenticated {
            request.push_str(&format!("X-Troll-Token: {}\r\n", self.token));
        }
        request.push_str("\r\n");
        request.push_str(&payload);
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap())
    }
    fn post(&self, path: &str, body: Value, expected: u16) -> Value {
        let (status, reply) = self.request("POST", path, Some(body), true);
        assert_eq!(status, expected, "{path}: {reply}");
        assert_eq!(reply["schema"], 1);
        reply
    }
    fn preview(&self, scope: &str, action: &str) -> Value {
        self.post(
            "/parking/preview",
            json!({"app":"orchard","scope":scope,"action":action}),
            200,
        )
    }
    fn park(&self, scope: &str) {
        let p = self.preview(scope, "park");
        self.post(
            "/parking/park",
            json!({"app":"orchard","scope":scope,"expected_tag":p["expected_tag"]}),
            200,
        );
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(self.dir.path().join("registry/registry.toml")).unwrap()
    }
    fn stop(&mut self) {
        if let Some(mut child) = self.server.take() {
            if child.try_wait().unwrap().is_none() {
                kill_process(Pid::from_child(&child), Signal::TERM).unwrap();
            }
            let deadline = Instant::now() + WAIT;
            loop {
                if let Some(exit) = child.try_wait().unwrap() {
                    assert!(exit.success());
                    break;
                }
                assert!(Instant::now() < deadline, "test server did not stop");
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop();
    }
}
fn claim(port: u16, name: &str) -> Permanent {
    Permanent {
        port,
        protocol: Protocol::Tcp,
        bind: "127.0.0.1".parse().unwrap(),
        project: "orchard".into(),
        service: name.into(),
        claimed: OffsetDateTime::now_utc().date(),
        claimed_by: "test".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: Some(name.into()),
    }
}
fn seed(f: &Fixture, port: u16, with_lease: bool) {
    f.store()
        .update(|r| {
            r.permanent.push(claim(port, "web"));
            if with_lease {
                let now = OffsetDateTime::now_utc();
                r.lease.push(Lease {
                    port: 20000,
                    protocol: Protocol::Udp,
                    bind: "127.0.0.1".parse().unwrap(),
                    project: "orchard".into(),
                    purpose: "preview".into(),
                    holder: "test".into(),
                    holder_pid: None,
                    leased_at: now,
                    expires_at: now + SignedDuration::hours(1),
                    component: Some("preview".into()),
                    group: None,
                });
            }
            Ok::<_, ()>(())
        })
        .unwrap();
}

#[test]
fn http_park_persists_across_service_restart_and_reactivates_claims_without_changing_leases() {
    let mut fixture = Fixture::new();
    seed(&fixture, 10000, true);
    fixture.start();
    fixture.park("claims");
    let (status, body) = fixture.request("GET", "/parking", None, false);
    assert_eq!(status, 200);
    assert_eq!(body["saved"].as_array().unwrap().len(), 1);
    assert_eq!(body["saved"][0]["project"], "orchard");
    assert_eq!(fixture.store().load().unwrap().lease.len(), 1);
    fixture.stop();
    fixture.start();
    let p = fixture.preview("claims", "reactivate");
    assert_eq!(p["complete"], true);
    fixture.post("/parking/reactivate",json!({"app":"orchard","scope":"claims","expected_tag":p["expected_tag"],"entries":p["entries"],"confirm_replacements":true}),200);
    let registry = fixture.store().load().unwrap();
    assert_eq!(registry.permanent.len(), 1);
    assert_eq!(registry.lease.len(), 1);
    assert!(registry.saved.is_empty());
}
#[test]
fn http_reactivation_proposes_replacements_without_signaling_original_listener() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let original = listener.local_addr().unwrap().port();
    let mut fixture = Fixture::new();
    seed(&fixture, original, false);
    fixture.start();
    fixture.park("all");
    let p = fixture.preview("all", "reactivate");
    assert_eq!(p["changed"], true);
    assert_ne!(p["entries"][0]["port"], original);
    assert_eq!(p["entries"][0]["reason"], "Still listening");
    let before = fixture.bytes();
    let body = json!({"app":"orchard","expected_tag":p["expected_tag"],"entries":p["entries"]});
    fixture.post("/parking/reactivate", body.clone(), 400);
    assert_eq!(fixture.bytes(), before);
    let mut body = body;
    body["confirm_replacements"] = json!(true);
    fixture.post("/parking/reactivate", body, 200);
    // Parking and reactivation leave the original socket available to its owner.
    assert!(TcpStream::connect(listener.local_addr().unwrap()).is_ok());
    assert_ne!(fixture.store().load().unwrap().permanent[0].port, original);
}
#[test]
fn http_rejects_stale_and_unauthenticated_mutations_without_changing_bytes() {
    let mut fixture = Fixture::new();
    seed(&fixture, 10000, false);
    fixture.start();
    let p = fixture.preview("all", "park");
    let before = fixture.bytes();
    let body = json!({"app":"orchard","expected_tag":p["expected_tag"]});
    assert_eq!(
        fixture
            .request("POST", "/parking/park", Some(body.clone()), false)
            .0,
        401
    );
    assert_eq!(fixture.bytes(), before);
    fixture
        .store()
        .update(|r| {
            r.permanent[0].service = "updated".into();
            Ok::<_, ()>(())
        })
        .unwrap();
    let before = fixture.bytes();
    fixture.post("/parking/park", body, 412);
    assert_eq!(fixture.bytes(), before);
    fixture.park("all");
    let p = fixture.preview("all", "reactivate");
    fixture
        .store()
        .update(|r| {
            r.permanent.push(Permanent {
                component: None,
                ..claim(10000, "other")
            });
            Ok::<_, ()>(())
        })
        .unwrap();
    let before = fixture.bytes();
    fixture.post("/parking/reactivate",json!({"app":"orchard","expected_tag":p["expected_tag"],"entries":p["entries"],"confirm_replacements":true}),412);
    assert_eq!(fixture.bytes(), before);
}
#[test]
fn http_release_removes_saved_and_active_scope_with_exact_confirmation() {
    let mut fixture = Fixture::new();
    seed(&fixture, 10000, true);
    fixture.start();
    fixture.park("claims");
    let p = fixture.preview("all", "release");
    assert_eq!(p["entries"].as_array().unwrap().len(), 2);
    let before = fixture.bytes();
    fixture.post(
        "/parking/release",
        json!({"app":"orchard","expected_tag":p["expected_tag"],"confirm":"wrong"}),
        409,
    );
    assert_eq!(fixture.bytes(), before);
    fixture.post(
        "/parking/release",
        json!({"app":"orchard","expected_tag":p["expected_tag"],"confirm":"orchard"}),
        200,
    );
    let r = fixture.store().load().unwrap();
    assert!(r.saved.is_empty());
    assert!(r.permanent.is_empty());
    assert!(r.lease.is_empty());
}
