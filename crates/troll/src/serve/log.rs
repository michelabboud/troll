use std::{
    fmt,
    io::{self, Write},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread,
    time::Duration,
};

const LOG_QUEUE_CAPACITY: usize = 128;
const LOG_FLUSH_TIMEOUT: Duration = Duration::from_millis(100);

#[derive(Clone)]
pub(super) struct Logger {
    lines: SyncSender<String>,
    dropped: Arc<AtomicUsize>,
}

pub(super) struct LogDrain {
    closing: Arc<OnceLock<String>>,
    finished: Receiver<()>,
}

impl Logger {
    pub(super) fn start(mut writer: impl Write + Send + 'static) -> io::Result<(Self, LogDrain)> {
        let (lines, pending) = mpsc::sync_channel::<String>(LOG_QUEUE_CAPACITY);
        let (done, finished) = mpsc::channel();
        let dropped = Arc::new(AtomicUsize::new(0));
        let closing = Arc::new(OnceLock::<String>::new());
        let worker_dropped = dropped.clone();
        let worker_closing = closing.clone();
        thread::Builder::new()
            .name("troll-serve-log".into())
            .spawn(move || {
                for line in pending {
                    if writeln!(writer, "{line}").is_err()
                        || report_dropped(&mut writer, &worker_dropped).is_err()
                    {
                        return;
                    }
                }
                if report_dropped(&mut writer, &worker_dropped).is_err() {
                    return;
                }
                if let Some(line) = worker_closing.get() {
                    let _ = writeln!(writer, "{line}");
                }
                let _ = writer.flush();
                let _ = done.send(());
            })?;
        Ok((Self { lines, dropped }, LogDrain { closing, finished }))
    }

    pub(super) fn line(&self, args: fmt::Arguments<'_>) {
        if let Err(TrySendError::Full(_)) = self.lines.try_send(args.to_string()) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn report_dropped(writer: &mut impl Write, dropped: &AtomicUsize) -> io::Result<()> {
    let count = dropped.swap(0, Ordering::Relaxed);
    if count != 0 {
        writeln!(writer, "troll serve dropped {count} log lines")?;
    }
    Ok(())
}

impl LogDrain {
    // Closing diagnostics have a separate slot so queue pressure cannot discard them.
    pub(super) fn set_closing(&self, args: fmt::Arguments<'_>) {
        let _ = self.closing.set(args.to_string());
    }

    pub(super) fn wait(self) {
        // A blocked stderr must not keep the process alive after HTTP has stopped.
        let _ = self.finished.recv_timeout(LOG_FLUSH_TIMEOUT);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, mpsc::Sender};

    use super::*;

    struct BlockedWriter {
        gate: Option<(Sender<()>, Receiver<()>)>,
        output: Arc<Mutex<Vec<u8>>>,
    }

    impl Write for BlockedWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if let Some((entered, resume)) = self.gate.take() {
                entered.send(()).unwrap();
                resume.recv().unwrap();
            }
            self.output.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn stalled_writer_drops_full_queue_lines_and_reports_the_count_on_recovery() {
        const WAIT: Duration = Duration::from_secs(5);

        let (entered, writing) = mpsc::channel();
        let (resume, blocked) = mpsc::channel();
        let output = Arc::new(Mutex::new(Vec::new()));
        let (log, drain) = Logger::start(BlockedWriter {
            gate: Some((entered, blocked)),
            output: output.clone(),
        })
        .unwrap();

        log.line(format_args!("first"));
        writing.recv_timeout(WAIT).unwrap();
        let (sent, queued) = mpsc::channel();
        let producer = thread::spawn(move || {
            for i in 0..LOG_QUEUE_CAPACITY {
                log.line(format_args!("queued {i}"));
            }
            log.line(format_args!("dropped first"));
            log.line(format_args!("dropped second"));
            let _ = sent.send(());
        });
        queued
            .recv_timeout(WAIT)
            .expect("log producer blocked behind stderr");
        drain.set_closing(format_args!("closing"));
        resume.send(()).unwrap();
        producer.join().unwrap();
        drain.finished.recv_timeout(WAIT).unwrap();

        let output = output.lock().unwrap();
        let mut lines = std::str::from_utf8(&output).unwrap().lines();
        assert_eq!(lines.next(), Some("first"));
        assert_eq!(lines.next(), Some("troll serve dropped 2 log lines"));
        for i in 0..LOG_QUEUE_CAPACITY {
            assert_eq!(lines.next(), Some(format!("queued {i}").as_str()));
        }
        assert_eq!(lines.next(), Some("closing"));
        assert_eq!(lines.next(), None);
    }
}
