//! How the window and the command line talk to the running recorder: one line in,
//! one line of JSON back, over a local socket only this user can reach.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};

use anyhow::{Context, Result, bail};
use interprocess::local_socket::{Listener, ListenerOptions, Name, Stream, prelude::*};
use serde::{Deserialize, Serialize};

use crate::filter::Label;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Status,
    Pause,
    Resume,
    Stop,
    /// Settings changed.
    Reload,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub paused: bool,
    /// What is playing now, already filtered.
    pub playing: Vec<Label>,
}

#[cfg(unix)]
fn socket_name(dir: &Path) -> Result<Name<'static>> {
    use interprocess::local_socket::GenericFilePath;
    Ok(dir.join("upto.sock").to_fs_name::<GenericFilePath>()?.into_owned())
}

/// Windows has no socket files, so the folder path makes the name unique.
#[cfg(windows)]
fn socket_name(dir: &Path) -> Result<Name<'static>> {
    use interprocess::local_socket::GenericNamespaced;
    let path: String =
        dir.to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    Ok(format!("upto-{path}").to_ns_name::<GenericNamespaced>()?.into_owned())
}

/// Opens the recorder's end. The caller must already hold the data folder's lock,
/// so a socket file that is still there was left by a crash.
pub fn listen(dir: &Path) -> Result<Listener> {
    #[cfg(unix)]
    let _ = std::fs::remove_file(dir.join("upto.sock"));
    ListenerOptions::new().name(socket_name(dir)?).create_sync().context("opening the control socket")
}

/// Answers one request. `handle` gets the command and returns the new status.
pub fn serve(stream: Stream, handle: impl FnOnce(Command) -> Option<Status>) -> Result<()> {
    let mut line = String::new();
    BufReader::new((&stream).take(200)).read_line(&mut line)?;
    let command: Command = serde_json::from_str(&line)?;
    if let Some(status) = handle(command) {
        (&stream).write_all((serde_json::to_string(&status)? + "\n").as_bytes())?;
    }
    Ok(())
}

/// Sends a command. Returns `None` if the recorder isn't running.
pub fn send(dir: &Path, command: Command) -> Result<Option<Status>> {
    let Ok(stream) = Stream::connect(socket_name(dir)?) else { return Ok(None) };
    (&stream).write_all((serde_json::to_string(&command)? + "\n").as_bytes())?;
    let mut reply = String::new();
    BufReader::new((&stream).take(1 << 20)).read_line(&mut reply)?;
    if reply.is_empty() {
        bail!("the recorder didn't answer");
    }
    Ok(Some(serde_json::from_str(&reply)?))
}

/// The window and the recorder are installed next to each other.
pub fn sibling(name: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let path = exe.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if !path.exists() {
        bail!("{} is missing", path.display());
    }
    Ok(path)
}

/// Starts a program that keeps running after this one closes. Its error messages
/// go to `log`, replacing what was there.
pub fn start_detached(path: &Path, args: &[&str], log: Option<&Path>) -> Result<()> {
    let errors = match log {
        Some(log) => std::fs::File::create(log)?.into(),
        None => Stdio::null(),
    };
    let mut command = Process::new(path);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(errors);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().with_context(|| format!("starting {}", path.display()))?;
    // Collects the exit status, so a finished program doesn't linger.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_commands() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(send(dir.path(), Command::Status).unwrap(), None);

        let listener = listen(dir.path()).unwrap();
        let server = std::thread::spawn(move || {
            let stream = listener.accept().unwrap();
            serve(stream, |c| Some(Status { paused: c == Command::Pause, playing: vec![] })).unwrap();
        });
        assert!(send(dir.path(), Command::Pause).unwrap().unwrap().paused);
        server.join().unwrap();
        assert_eq!(send(dir.path(), Command::Status).unwrap(), None);
    }
}
