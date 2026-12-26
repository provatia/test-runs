//! The tool's executable, as it serves.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

/// The tool's executable, serving, with what it writes to its standard
/// output. It is killed when dropped.
#[derive(Debug)]
pub(crate) struct ServedExecutable {
    pub(crate) child: Child,
    output: Arc<Mutex<Vec<u8>>>,
    reader: Option<JoinHandle<()>>,
}

impl ServedExecutable {
    /// Spawns `command`, keeping its standard output.
    pub(crate) fn spawn(command: &mut Command) -> Self {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("the tool's executable starts");
        let mut stdout = child.stdout.take().expect("the executable's output");
        let output = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&output);
        let reader = thread::spawn(move || {
            let mut chunk = [0; 4096];
            // The pipe ends when the executable is killed; an error reading
            // it ends the output kept, which the test then shows.
            while let Ok(read @ 1..) = stdout.read(&mut chunk) {
                kept.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..read]);
            }
        });
        Self {
            child,
            output,
            reader: Some(reader),
        }
    }

    /// What the executable has written so far.
    pub(crate) fn output(&self) -> String {
        let output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&output).into_owned()
    }
}

impl Drop for ServedExecutable {
    fn drop(&mut self) {
        // An executable that has exited already cannot be killed, and is
        // reaped by the wait below.
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            // A reader that panicked has kept what it read before.
            let _ = reader.join();
        }
    }
}
