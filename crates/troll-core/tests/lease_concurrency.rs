mod common;

use std::{
    env,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    sync::Barrier,
    thread,
    time::Duration,
};

use troll_core::{
    Lease, LeaseRequest, ListenerCheck, Policy, ProbeError, Store, SystemClock, lease,
};

use common::TestHome;

const THREADS: usize = 32;
const PROCESSES: usize = 4;
const LEASES_PER_PROCESS: usize = 8;
const LOCK_TIMEOUT: Duration = Duration::from_secs(30);
const WORKER_HOME_ENV: &str = "TROLL_CORE_CONCURRENCY_TEST_HOME";
const PROCESS_TEST_NAME: &str = "concurrent_processes_assign_distinct_ports";
const READY: &str = "troll-lease-worker-ready";
const START: u8 = b'g';
const PORT_PREFIX: &str = "leased-port=";

struct Silent;

impl ListenerCheck for Silent {
    fn is_listening(&self, _: u16) -> Result<bool, ProbeError> {
        Ok(false)
    }
}

fn assign(store: &Store, bind: Option<IpAddr>) -> Lease {
    lease(
        store,
        &Policy::default(),
        &Silent,
        &SystemClock,
        LeaseRequest {
            protocol: troll_core::Protocol::Tcp,
            project: "concurrent".into(),
            purpose: "concurrency test".into(),
            holder: "test-worker".into(),
            holder_pid: None,
            duration: None,
            bind,
        },
    )
    .unwrap()
}

fn assert_registry_ports(home: &TestHome, mut returned: Vec<u16>, count: usize) {
    assert_eq!(returned.len(), count);
    returned.sort_unstable();
    assert!(
        returned.windows(2).all(|pair| pair[0] != pair[1]),
        "{returned:?}"
    );

    let mut recorded: Vec<_> = home
        .store()
        .load()
        .unwrap()
        .lease
        .into_iter()
        .map(|lease| lease.port)
        .collect();
    recorded.sort_unstable();
    assert_eq!(recorded, returned);
}

fn thread_ports(home: &TestHome, bind_for: impl Fn(usize) -> Option<IpAddr>) -> Vec<u16> {
    let barrier = Barrier::new(THREADS);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..THREADS)
            .map(|index| {
                let bind = bind_for(index);
                let barrier = &barrier;
                scope.spawn(move || {
                    let store = home.store().with_lock_timeout(LOCK_TIMEOUT);
                    barrier.wait();
                    assign(&store, bind).port
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    })
}

#[test]
fn concurrent_threads_assign_distinct_ports() {
    let home = TestHome::new();
    let ports = thread_ports(&home, |_| None);
    assert_registry_ports(&home, ports, THREADS);
}

#[test]
fn concurrent_threads_with_ipv4_and_ipv6_binds_assign_distinct_ports() {
    let home = TestHome::new();
    let binds = [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ];
    let ports = thread_ports(&home, |index| Some(binds[index % binds.len()]));
    assert_registry_ports(&home, ports, THREADS);
}

#[test]
fn concurrent_processes_assign_distinct_ports() {
    if let Some(home) = env::var_os(WORKER_HOME_ENV) {
        run_worker(PathBuf::from(home));
        return;
    }

    let home = TestHome::new();
    let binary = env::current_exe().unwrap();
    let mut workers: Vec<_> = (0..PROCESSES)
        .map(|_| {
            let mut child = Command::new(&binary)
                .args(["--exact", PROCESS_TEST_NAME, "--nocapture"])
                .env(WORKER_HOME_ENV, home.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let stdout = BufReader::new(child.stdout.take().unwrap());
            Worker { child, stdout }
        })
        .collect();

    for worker in &mut workers {
        worker.wait_until_ready();
    }
    for worker in &mut workers {
        worker
            .child
            .stdin
            .take()
            .unwrap()
            .write_all(&[START])
            .unwrap();
    }
    let outputs: Vec<_> = workers.into_iter().map(Worker::finish).collect();

    let mut ports = Vec::new();
    for (status, output) in outputs {
        assert!(status.success(), "leaser exited with {status}: {output}");
        let assigned: Vec<u16> = output
            .lines()
            .filter_map(|line| line.split_once(PORT_PREFIX))
            .map(|(_, port)| port.trim().parse().unwrap())
            .collect();
        assert_eq!(assigned.len(), LEASES_PER_PROCESS, "{output}");
        ports.extend(assigned);
    }
    assert_registry_ports(&home, ports, PROCESSES * LEASES_PER_PROCESS);
}

fn run_worker(home: PathBuf) {
    println!("{READY}");
    io::stdout().flush().unwrap();
    let mut start = [0];
    io::stdin().read_exact(&mut start).unwrap();
    assert_eq!(start, [START]);

    let store = common::open_store(home).with_lock_timeout(LOCK_TIMEOUT);
    for _ in 0..LEASES_PER_PROCESS {
        println!("{PORT_PREFIX}{}", assign(&store, None).port);
    }
}

struct Worker {
    child: Child,
    stdout: BufReader<ChildStdout>,
}

impl Worker {
    fn wait_until_ready(&mut self) {
        let mut line = String::new();
        loop {
            assert_ne!(
                self.stdout.read_line(&mut line).unwrap(),
                0,
                "leaser exited before reaching the start barrier"
            );
            if line.trim_end().ends_with(READY) {
                return;
            }
            line.clear();
        }
    }

    fn finish(mut self) -> (std::process::ExitStatus, String) {
        let mut output = String::new();
        self.stdout.read_to_string(&mut output).unwrap();
        (self.child.wait().unwrap(), output)
    }
}
