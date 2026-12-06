use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use troll_core::Store;

static NEXT_HOME: AtomicUsize = AtomicUsize::new(0);

pub struct TestHome(PathBuf);

impl TestHome {
    pub fn new() -> Self {
        loop {
            let sequence = NEXT_HOME.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("troll-lease-test-{}-{sequence}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(fs::canonicalize(&path).unwrap()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create test home '{}': {error}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn store(&self) -> Store {
        open_store(self.path())
    }
}

pub fn open_store(path: impl Into<PathBuf>) -> Store {
    let store = Store::new(path);
    #[cfg(windows)]
    let store = store.without_dir_sync();
    store
}

impl Drop for TestHome {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(self.path()) {
            let path = self.path().display();
            if thread::panicking() {
                eprintln!("remove test home '{path}': {error}");
            } else {
                panic!("remove test home '{path}': {error}");
            }
        }
    }
}
