//! Single-instance coordination through a local socket in the app data directory.
//!
//! The first instance listens on the socket; a second launch finds the socket occupied,
//! sends it a command (by default "show the status window"), and exits. The protocol is
//! one command per line of UTF-8 text.
//!
//! On Unix the socket is a Unix domain socket at `<app data dir>/instance.sock`. On
//! Windows it is a loopback TCP listener whose port is written to
//! `<app data dir>/instance.port`.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::paths;

/// A command another launch (or the CLI arguments) sends to the running instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceCommand {
    ShowStatus,
    Toggle,
    Cancel,
    PasteLast,
}

impl InstanceCommand {
    pub const ALL: [InstanceCommand; 4] = [
        InstanceCommand::ShowStatus,
        InstanceCommand::Toggle,
        InstanceCommand::Cancel,
        InstanceCommand::PasteLast,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            InstanceCommand::ShowStatus => "show-status",
            InstanceCommand::Toggle => "toggle",
            InstanceCommand::Cancel => "cancel",
            InstanceCommand::PasteLast => "paste-last",
        }
    }

    pub fn parse(line: &str) -> Option<InstanceCommand> {
        InstanceCommand::ALL
            .into_iter()
            .find(|c| c.as_str() == line.trim())
    }
}

impl fmt::Display for InstanceCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Acquiring the socket failed because another instance already owns it.
#[derive(Debug)]
pub struct AlreadyRunning;

impl fmt::Display for AlreadyRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("another Sotto instance is already running")
    }
}

impl std::error::Error for AlreadyRunning {}

/// The running instance's listener; dropping it releases and removes the socket.
pub struct InstanceServer {
    path: PathBuf,
    commands: Receiver<InstanceCommand>,
    #[cfg(unix)]
    _listener: std::os::unix::net::UnixListener,
    #[cfg(windows)]
    _listener: std::net::TcpListener,
}

impl InstanceServer {
    /// Takes the socket at `path` for this process.
    ///
    /// If another live instance answers on it, returns [`AlreadyRunning`]. A stale socket
    /// file left by a crashed process is replaced.
    #[cfg(unix)]
    pub fn acquire(path: &Path) -> io::Result<Result<InstanceServer, AlreadyRunning>> {
        use std::os::unix::net::{UnixListener, UnixStream};

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if path.exists() {
            // A live listener answers a connect; a stale socket file refuses it.
            if UnixStream::connect(path).is_ok() {
                return Ok(Err(AlreadyRunning));
            }
            // Remove the stale socket; if removal fails, binding below reports why.
            let _ = std::fs::remove_file(path);
        }

        let listener = match UnixListener::bind(path) {
            Ok(listener) => listener,
            Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
                return Ok(Err(AlreadyRunning));
            }
            Err(err) => return Err(err),
        };

        let (tx, rx) = mpsc::channel();
        let listener_thread = listener
            .try_clone()
            .map_err(|e| io::Error::new(e.kind(), format!("cannot clone instance listener: {e}")))?;
        thread::Builder::new()
            .name("sotto-instance".to_owned())
            .spawn(move || accept_loop_unix(listener_thread, tx))
            .map_err(|e| io::Error::new(e.kind(), format!("cannot start instance thread: {e}")))?;

        Ok(Ok(InstanceServer { path: path.to_owned(), commands: rx, _listener: listener }))
    }

    /// Windows: a loopback TCP listener whose port is recorded in `path`.
    #[cfg(windows)]
    pub fn acquire(path: &Path) -> io::Result<Result<InstanceServer, AlreadyRunning>> {
        use std::net::{TcpListener, TcpStream};

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(port) = text.trim().parse::<u16>() {
                if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                    return Ok(Err(AlreadyRunning));
                }
            }
            let _ = std::fs::remove_file(path);
        }

        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        std::fs::write(path, port.to_string())?;

        let (tx, rx) = mpsc::channel();
        let listener_thread = listener.try_clone()?;
        thread::Builder::new()
            .name("sotto-instance".to_owned())
            .spawn(move || accept_loop_tcp(listener_thread, tx))
            .map_err(|e| io::Error::new(e.kind(), format!("cannot start instance thread: {e}")))?;

        Ok(Ok(InstanceServer { path: path.to_owned(), commands: rx, _listener: listener }))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Commands received from other launches, in arrival order.
    pub fn commands(&self) -> &Receiver<InstanceCommand> {
        &self.commands
    }
}

impl Drop for InstanceServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Sends a command to the running instance. Fails when nothing is listening.
#[cfg(unix)]
pub fn send_command(path: &Path, command: InstanceCommand) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(path)?;
    stream.write_all(format!("{command}\n").as_bytes())?;
    stream.flush()
}

/// Sends a command to the running instance. Fails when nothing is listening.
#[cfg(windows)]
pub fn send_command(path: &Path, command: InstanceCommand) -> io::Result<()> {
    use std::io::Write;
    use std::net::TcpStream;

    let text = std::fs::read_to_string(path)?;
    let port: u16 = text
        .trim()
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "instance port file is invalid"))?;
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.write_all(format!("{command}\n").as_bytes())?;
    stream.flush()
}

#[cfg(not(any(unix, windows)))]
pub fn send_command(_path: &Path, _command: InstanceCommand) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "single instance is not supported on this OS"))
}

#[cfg(unix)]
fn accept_loop_unix(listener: std::os::unix::net::UnixListener, tx: Sender<InstanceCommand>) {
    use std::io::{BufRead, BufReader};

    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if let Some(command) = InstanceCommand::parse(&line)
                && tx.send(command).is_err()
            {
                return;
            }
        }
    }
}

#[cfg(windows)]
fn accept_loop_tcp(listener: std::net::TcpListener, tx: Sender<InstanceCommand>) {
    use std::io::{BufRead, BufReader};

    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if let Some(command) = InstanceCommand::parse(&line)
                && tx.send(command).is_err()
            {
                return;
            }
        }
    }
}

/// The socket path for the current platform, inside the app data directory.
pub fn socket_path() -> Option<PathBuf> {
    paths::socket_path()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn temp_socket(name: &str) -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            % 1_000_000_000;
        std::env::temp_dir().join(format!("s{pid}{tag}{n}.sock", pid = std::process::id(), tag = name))
    }

    #[test]
    fn commands_round_trip_through_text() {
        for command in InstanceCommand::ALL {
            assert_eq!(InstanceCommand::parse(command.as_str()), Some(command));
            assert_eq!(InstanceCommand::parse(&format!(" {} ", command)), Some(command));
        }
        assert_eq!(InstanceCommand::parse(""), None);
        assert_eq!(InstanceCommand::parse("reveal-all"), None);
    }

    #[cfg(unix)]
    #[test]
    fn second_acquire_reports_already_running_and_commands_are_delivered() {
        let path = temp_socket("acquire");
        let server = InstanceServer::acquire(&path).unwrap().ok().expect("first acquire succeeds");

        assert!(matches!(
            InstanceServer::acquire(&path).unwrap(),
            Err(AlreadyRunning)
        ));

        send_command(&path, InstanceCommand::ShowStatus).unwrap();
        send_command(&path, InstanceCommand::Toggle).unwrap();
        let first = server.commands().recv_timeout(Duration::from_secs(5)).unwrap();
        let second = server.commands().recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((first, second), (InstanceCommand::ShowStatus, InstanceCommand::Toggle));

        drop(server);
        assert!(!path.exists(), "dropping the server removes the socket file");
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn a_stale_socket_file_does_not_block_a_new_instance() {
        let path = temp_socket("stale");
        // A bound-then-dropped std listener leaves the socket file behind without a
        // listener answering on it, like a crashed process would.
        {
            let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
            drop(listener);
        }
        assert!(path.exists(), "stale socket file should exist before acquire");

        let server = InstanceServer::acquire(&path).unwrap().ok().expect("stale socket is replaced");
        send_command(&path, InstanceCommand::ShowStatus).unwrap();
        assert_eq!(
            server.commands().recv_timeout(Duration::from_secs(5)).unwrap(),
            InstanceCommand::ShowStatus
        );

        drop(server);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn socket_path_lives_in_the_app_data_directory() {
        let path = socket_path().expect("app data directory exists on desktop platforms");
        assert!(path.starts_with(paths::app_data_dir().unwrap()));
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), paths::SOCKET_FILE);
    }
}
