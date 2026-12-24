//! Shutdown of the real program on SIGTERM, the signal systemd sends.
#![cfg(unix)]

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

const EMAIL: &str = "lehrer@example.org";
const TIMEOUT: Duration = Duration::from_secs(15);

/// Temporary working directory, removed at the end of the test.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("florg-shutdown-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

/// The running server, killed if the test fails before it has exited.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// Reads log lines until one contains `text`. Fails if the log ends before.
fn wait_for_log(log: &Receiver<String>, text: &str) {
    loop {
        let line = log
            .recv_timeout(TIMEOUT)
            .unwrap_or_else(|error| panic!("no log line with {text:?}: {error}"));
        if line.contains(text) {
            return;
        }
    }
}

fn request_login_link(address: SocketAddr) {
    let body = format!(r#"{{"email":"{EMAIL}"}}"#);
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    write!(
        stream,
        "POST /api/auth/request-link HTTP/1.1\r\nHost: {address}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
}

#[test]
fn sigterm_waits_for_a_mail_being_sent() {
    let dir = TempDir::new();
    // A mail server that accepts the connection and then stays silent.
    let mail_server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mail_port = mail_server.local_addr().unwrap().port();
    // Reserve a free port and release it for the program.
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();

    let florg = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_florg"));
        command
            .current_dir(&dir.0)
            .env("FLORG_DATABASE_URL", "sqlite://florg.db?mode=rwc")
            .env("FLORG_BIND", address.to_string())
            .env("FLORG_SMTP_HOST", "127.0.0.1")
            .env("FLORG_SMTP_PORT", mail_port.to_string())
            .env("FLORG_SMTP_USER", "user")
            .env("FLORG_SMTP_PASSWORD", "password")
            .env("FLORG_MAIL_FROM", "florg@example.org")
            .env("RUST_LOG", "info");
        command
    };

    let account = florg()
        .args(["account", "set", "--email", EMAIL])
        .output()
        .unwrap();
    assert!(account.status.success(), "{account:?}");

    let mut server = Server(florg().stdout(Stdio::piped()).spawn().unwrap());
    let stdout = server.0.stdout.take().unwrap();
    let (log_sender, log) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if log_sender.send(line).is_err() {
                break;
            }
        }
    });
    let (mail_sender, mail) = mpsc::channel();
    thread::spawn(move || {
        if let Ok((connection, _)) = mail_server.accept() {
            mail_sender.send(connection).ok();
        }
    });

    wait_for_log(&log, "florg listening");
    request_login_link(address);
    let mail_connection = mail
        .recv_timeout(TIMEOUT)
        .expect("florg should contact the mail server");

    let kill = Command::new("kill")
        .args(["-TERM", &server.0.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());
    wait_for_log(&log, "shutting down");

    // The mail is still being sent, so the program must not have given up on
    // it: it notices that the mail server hangs up, and only then exits.
    drop(mail_connection);
    wait_for_log(&log, "could not send login mail");
    let status = server.0.wait().unwrap();
    assert!(status.success(), "{status}");
}
