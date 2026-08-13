use anyhow::Result;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use tracing::{error, warn};

#[cfg(unix)]
pub fn socket_path() -> Result<PathBuf> {
    let dir = crate::models::data_dir()?;
    Ok(dir.join("grunt-bone.sock"))
}

#[derive(Clone, Copy, Debug)]
pub enum IpcCommand {
    Dictation,
    PasteLast,
    Grunt,
}

#[cfg(unix)]
impl IpcCommand {
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            IpcCommand::Dictation => b"dictation",
            IpcCommand::PasteLast => b"paste_last",
            IpcCommand::Grunt => b"grunt",
        }
    }
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        match b {
            b"dictation" => Some(IpcCommand::Dictation),
            b"paste_last" => Some(IpcCommand::PasteLast),
            b"grunt" => Some(IpcCommand::Grunt),
            _ => None,
        }
    }
}

#[cfg(unix)]
pub fn send_trigger(cmd: IpcCommand) -> Result<()> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(&path)?;
    stream.write_all(cmd.as_bytes())?;
    Ok(())
}

#[cfg(unix)]
pub fn start_listener(
    tx: std::sync::mpsc::Sender<IpcCommand>,
    waker: Box<dyn Fn() + Send + Sync>,
) -> Result<()> {
    let path = socket_path()?;
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let mut buf = [0; 64];
                    if let Ok(n) = stream.read(&mut buf) {
                        if let Some(cmd) = IpcCommand::from_bytes(&buf[..n]) {
                            let _ = tx.send(cmd);
                            waker();
                        } else {
                            warn!("unknown ipc command received");
                        }
                    }
                }
                Err(e) => {
                    error!("ipc listener error: {e}");
                    break;
                }
            }
        }
    });
    Ok(())
}

#[cfg(not(unix))]
pub fn send_trigger(_cmd: IpcCommand) -> Result<()> {
    anyhow::bail!("IPC trigger is only supported on Unix")
}

#[cfg(not(unix))]
pub fn start_listener(_tx: std::sync::mpsc::Sender<IpcCommand>) -> Result<()> {
    Ok(())
}
