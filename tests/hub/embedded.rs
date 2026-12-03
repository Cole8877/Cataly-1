use std::future::pending;
use std::io;
use std::net::TcpListener;
use std::os::unix::fs::DirBuilderExt as _;
use std::os::unix::net::{UnixListener, UnixStream as StdUnixStream};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cataly::EmbeddedHub;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::support::{TestHub, patience};

const LIMIT: Duration = Duration::from_secs(8);
const FOLLOW: &str = "{\"v\":1,\"id\":42,\"method\":\"lead.events.follow\"}\n";
const STOP: &str = "{\"v\":1,\"id\":44,\"method\":\"hub.stop\"}\n";

fn child(hub: &TestHub, case: &str) -> Command {
    let sandbox = hub.command(&[]);
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env_clear()
        .envs(
            sandbox
                .get_envs()
                .filter_map(|(key, value)| value.map(|value| (key, value))),
        )
        .env("CATALY_TEST_GATEWAY_CASE", case)
        .args([
            "--exact",
            "embedded::gateway_child",
            "--ignored",
            "--nocapture",
        ]);
    cmd
}

#[test]
fn embedded_follow_shares_socket_admission_and_releases_on_disconnect() {
    let mut hub = TestHub::new("");
    hub.child = Some(child(&hub, "follow").spawn().unwrap());
    assert!(hub.wait_exit(LIMIT).success());
    assert!(!hub.socket().exists());
}

#[test]
fn gateway_bind_failure_shuts_down_the_hub() {
    let mut hub = TestHub::new("");
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    hub.child = Some(
        child(&hub, "gateway_bind")
            .env(
                "CATALY_TEST_GATEWAY_ADDRESS",
                listener.local_addr().unwrap().to_string(),
            )
            .spawn()
            .unwrap(),
    );
    assert!(hub.wait_exit(LIMIT).success());
    assert!(!hub.socket().exists());
}

#[test]
fn an_occupied_hub_socket_prevents_the_gateway_from_starting() {
    let mut hub = TestHub::new("");
    let path = hub.socket();
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(path.parent().unwrap())
        .unwrap();
    let _listener = UnixListener::bind(&path).unwrap();
    hub.child = Some(child(&hub, "hub_bind").spawn().unwrap());
    assert!(hub.wait_exit(LIMIT).success());
    assert!(StdUnixStream::connect(&path).is_ok());
}

#[test]
#[ignore = "the process tests run this entry point with a sandboxed environment"]
fn gateway_child() {
    let case = std::env::var("CATALY_TEST_GATEWAY_CASE").unwrap();
    match case.as_str() {
        "follow" => assert_eq!(
            cataly::run_with_gateway(|hub| async move {
                tokio::time::timeout(patience(LIMIT), mixed_follows(hub)).await?
            }),
            ExitCode::SUCCESS
        ),
        "gateway_bind" => {
            let address = std::env::var("CATALY_TEST_GATEWAY_ADDRESS")
                .unwrap()
                .parse::<std::net::SocketAddr>()
                .unwrap();
            let failed_bind = Arc::new(AtomicBool::new(false));
            let witnessed = Arc::clone(&failed_bind);
            assert_eq!(
                cataly::run_with_gateway(move |_hub| async move {
                    let error = tokio::net::TcpListener::bind(address).await.unwrap_err();
                    assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
                    witnessed.store(true, Ordering::Relaxed);
                    Err(error)
                }),
                ExitCode::FAILURE
            );
            assert!(failed_bind.load(Ordering::Relaxed));
        }
        "hub_bind" => {
            let started = Arc::new(AtomicBool::new(false));
            let witnessed = Arc::clone(&started);
            assert_eq!(
                cataly::run_with_gateway(move |_| {
                    witnessed.store(true, Ordering::Relaxed);
                    std::future::ready(Ok(()))
                }),
                ExitCode::from(4)
            );
            assert!(!started.load(Ordering::Relaxed));
        }
        _ => panic!("unknown embedded hub test case {case}"),
    }
}

async fn socket_request(path: &Path, request: &str) -> (BufReader<UnixStream>, String) {
    let mut stream = UnixStream::connect(path).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
    (reader, line)
}

async fn mixed_follows(hub: EmbeddedHub) -> io::Result<()> {
    let mut tasks = JoinSet::new();
    let mut receivers = Vec::new();
    let mut sample = String::new();
    for _ in 0..63 {
        let (out, mut receiver) = mpsc::channel(1);
        let hub = hub.clone();
        tasks.spawn(async move { hub.follow(42, Value::Null, out).await });
        sample = receiver.recv().await.unwrap();
        receivers.push(receiver);
    }
    let (_socket_follower, line) = socket_request(hub.socket_path(), FOLLOW).await;
    assert_eq!(line.strip_suffix('\n'), Some(sample.as_str()));
    let frame: Value = serde_json::from_str(&sample).unwrap();
    assert_eq!(frame["item"]["status"]["phase"], "not_started");

    let (out, mut receiver) = mpsc::channel(1);
    hub.follow(43, Value::Null, out).await;
    let refusal: Value = serde_json::from_str(&receiver.recv().await.unwrap()).unwrap();
    assert_eq!(refusal["id"], 43);
    assert_eq!(refusal["err"]["code"], "busy");

    // The idle ring gives the follower no other wakeup. Disconnect alone must release its slot.
    drop(receivers.pop().unwrap());
    tasks.join_next().await.unwrap().unwrap();
    let (_stop, line) = socket_request(hub.socket_path(), STOP).await;
    assert!(serde_json::from_str::<Value>(&line).unwrap()["ok"].is_object());
    pending().await
}
