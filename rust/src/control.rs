//! Local control socket for the LAN web remote (`control.sock` in the
//! data dir). The web server forwards shuffle/repeat/rescan actions
//! here; requests are executed on the UI thread via `drain` in `ui::App::tick`.
//! The socket lives in the per-user data directory, so only local
//! processes of this user can reach it. Unix only.

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::net::UnixListener;

pub struct ControlState {
    pub shuffle: bool,
    pub repeat: &'static str,
    pub current_path: Option<String>,
    pub next_path: Option<String>,
}

pub enum ControlRequest {
    Command {
        action: String,
        respond: Sender<ControlState>,
    },
}

#[cfg(not(unix))]
pub fn serve(_dir: &Path) -> Option<Receiver<ControlRequest>> {
    None
}

#[cfg(unix)]
pub fn serve(dir: &Path) -> Option<Receiver<ControlRequest>> {
    let (send, receive) = mpsc::channel();
    let path = dir.join("control.sock");
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    std::thread::spawn(move || {
        for connection in listener.incoming() {
            let Ok(stream) = connection else {
                continue;
            };
            let send = send.clone();
            std::thread::spawn(move || {
                let Ok(mut writer) = stream.try_clone() else {
                    return;
                };
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let action = serde_json::from_str::<serde_json::Value>(&line)
                    .ok()
                    .and_then(|value| value.get("action")?.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let (respond_send, respond_recv) = mpsc::channel();
                if send
                    .send(ControlRequest::Command {
                        action,
                        respond: respond_send,
                    })
                    .is_err()
                {
                    return;
                }
                if let Ok(state) = respond_recv.recv_timeout(Duration::from_secs(3)) {
                    let _ = writeln!(
                        writer,
                        "{}",
                        serde_json::json!({"shuffle": state.shuffle, "repeat": state.repeat, "current_path": state.current_path, "next_path": state.next_path})
                    );
                }
            });
        }
    });
    Some(receive)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn answers_state_query() {
        let dir = std::env::temp_dir().join(format!("wdvx-control-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let receive = serve(&dir).expect("serve");
        let mut client = UnixStream::connect(dir.join("control.sock")).unwrap();
        client.write_all(b"{\"action\":\"state\"}\n").unwrap();
        let request = receive.recv_timeout(Duration::from_secs(3)).unwrap();
        let ControlRequest::Command { action, respond } = request;
        assert_eq!(action, "state");
        respond
            .send(ControlState {
                shuffle: true,
                repeat: "All",
                current_path: None,
                next_path: None,
            })
            .unwrap();
        let mut line = String::new();
        BufReader::new(client).read_line(&mut line).unwrap();
        assert!(line.contains("\"shuffle\":true"), "line={line}");
        assert!(line.contains("\"repeat\":\"All\""), "line={line}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
