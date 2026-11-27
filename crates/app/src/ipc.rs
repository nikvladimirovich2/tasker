//! Single instance + commands for the running instance (`tasker --add "..."`, `tasker --show`).
//!
//! One local socket does both jobs: whoever binds it is the primary instance; later launches
//! connect, send one line and exit. Windows: a named pipe; Linux: `$XDG_RUNTIME_DIR/tasker.sock`.

use std::io::{BufRead, BufReader, Write};

use interprocess::local_socket::{prelude::*, GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Show,
    Add(String),
}

impl Command {
    fn encode(&self) -> String {
        match self {
            Command::Show => "show\n".into(),
            Command::Add(t) => format!("add {}\n", t.replace(['\n', '\r'], " ")),
        }
    }
    fn decode(line: &str) -> Option<Command> {
        let line = line.trim_end_matches(['\n', '\r']);
        if line == "show" {
            Some(Command::Show)
        } else {
            line.strip_prefix("add ").map(|t| Command::Add(t.to_string()))
        }
    }
}

fn name() -> std::io::Result<Name<'static>> {
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into());
    let suffix = std::env::var("TASKER_INSTANCE").unwrap_or_default();
    if cfg!(windows) {
        format!("tasker-{user}{suffix}.sock").to_ns_name::<GenericNamespaced>()
    } else {
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
        format!("{dir}/tasker{suffix}.sock").to_fs_name::<GenericFilePath>()
    }
}

/// Send a command to the running instance. Returns the reply ("ok" / "err ...").
pub fn send(cmd: &Command) -> std::io::Result<String> {
    let conn = Stream::connect(name()?)?;
    let mut conn = BufReader::new(conn);
    conn.get_mut().write_all(cmd.encode().as_bytes())?;
    let mut reply = String::new();
    conn.read_line(&mut reply)?;
    Ok(reply.trim().to_string())
}

pub enum Bind {
    /// We are the primary instance; the listener runs `handler` for each command.
    Primary,
    /// Another instance is running.
    Secondary,
}

/// `handler` returns the reply line for a command (runs on the listener thread).
pub fn bind(handler: impl Fn(Command) -> String + Send + 'static) -> std::io::Result<Bind> {
    // Already running? (also detects a stale Linux socket file: connect fails -> overwrite)
    if Stream::connect(name()?).is_ok() {
        return Ok(Bind::Secondary);
    }
    let listener = match ListenerOptions::new().name(name()?).try_overwrite(true).create_sync() {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => return Ok(Bind::Secondary),
        Err(e) => return Err(e),
    };
    std::thread::Builder::new().name("ipc".into()).spawn(move || {
        for conn in listener.incoming().filter_map(Result::ok) {
            let mut conn = BufReader::new(conn);
            let mut line = String::new();
            if conn.read_line(&mut line).is_err() {
                continue;
            }
            let reply = match Command::decode(&line) {
                Some(c) => handler(c),
                None => "err unknown command".into(),
            };
            let _ = conn.get_mut().write_all(format!("{reply}\n").as_bytes());
        }
    })?;
    Ok(Bind::Primary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode() {
        for c in [Command::Show, Command::Add("Buy milk !1 @tomorrow 18:30".into())] {
            assert_eq!(Command::decode(&c.encode()), Some(c));
        }
        assert_eq!(Command::decode("add a\nb"), Some(Command::Add("a\nb".into())));
        assert_eq!(Command::decode("nope"), None);
    }

    #[test]
    fn second_bind_sees_the_first_and_commands_arrive() {
        std::env::set_var("TASKER_INSTANCE", format!("-test-{}", std::process::id()));
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(matches!(
            bind(move |c| {
                tx.send(c).unwrap();
                "ok".into()
            })
            .unwrap(),
            Bind::Primary
        ));
        assert!(matches!(bind(|_| "ok".into()).unwrap(), Bind::Secondary));
        assert_eq!(send(&Command::Add("hello".into())).unwrap(), "ok");
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), Command::Add("hello".into()));
    }
}
