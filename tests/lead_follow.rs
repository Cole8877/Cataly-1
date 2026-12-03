//! Lead event followers through a real control socket and the fake OMP rpc-ui peer.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{TestHub, patience};

const FOLLOW: &str = r#"{"v":1,"id":42,"method":"lead.events.follow"}"#;
const MAX_LINE: usize = 1024 * 1024;

fn hub() -> TestHub {
    let hub = TestHub::new("");
    let omp = hub.install_fake("omp");
    for flag in ["rpc", "turns"] {
        hub.fixture("omp", flag, Some(""));
    }
    let work = hub.root.join("work");
    std::fs::create_dir(&work).unwrap();
    hub.write_config(&format!(
        "[omp]\npath = \"{}\"\n[lead]\nmodel = \"fake/primary\"\ncwd = \"{}\"\nautostart = false\nidle_sleep = \"0s\"\n",
        omp.display(), work.display(),
    ));
    hub
}

fn rpc(hub: &TestHub, method: &str, params: &Value) -> Value {
    let reply =
        hub.request(&json!({"v": 1, "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("ok").is_some(), "{reply}");
    reply["ok"].clone()
}

fn start_lead(hub: &TestHub) {
    // The socket answers before the independent OMP probe completes.
    hub.until(Duration::from_secs(8), || {
        let status = rpc(hub, "status", &Value::Null);
        status["omp"].is_object().then(|| {
            assert!(status["omp"]["error"].is_null(), "{}", status["omp"]);
        })
    });
    rpc(hub, "lead.start", &Value::Null);
}

fn open(hub: &TestHub, request: &str) -> BufReader<UnixStream> {
    let mut stream = UnixStream::connect(hub.socket()).unwrap();
    stream
        .set_read_timeout(Some(patience(Duration::from_secs(8))))
        .unwrap();
    writeln!(stream, "{request}").unwrap();
    BufReader::new(stream)
}

fn next(reader: &mut BufReader<UnixStream>) -> Value {
    let mut line = String::new();
    let bytes = reader.read_line(&mut line).unwrap();
    assert!(
        (1..=MAX_LINE).contains(&bytes),
        "stream line bytes: {bytes}"
    );
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["v"], 1, "{reply}");
    assert_eq!(reply["id"], 42, "{reply}");
    assert!(reply["item"].is_object(), "{reply}");
    reply["item"].clone()
}

fn until(reader: &mut BufReader<UnixStream>, mut found: impl FnMut(&Value) -> bool) -> Value {
    let deadline = Instant::now() + patience(Duration::from_secs(8));
    loop {
        let item = next(reader);
        if found(&item) {
            return item;
        }
        assert!(Instant::now() < deadline, "timed out following Lead events");
    }
}

fn message(item: &Value, text: &str) -> Option<u64> {
    item["page"]["events"].as_array()?.iter().find_map(|row| {
        (row[1]["kind"] == "message" && row[1]["role"] == "assistant" && row[1]["text"] == text)
            .then(|| row[0].as_u64())
            .flatten()
    })
}

#[test]
fn lead_event_follow_pushes_initial_status_heartbeats_and_replays_after_child_replacement() {
    let mut hub = hub();
    hub.start();
    let mut follower = open(&hub, FOLLOW);
    assert_eq!(
        next(&mut follower),
        json!({
            "status": {"phase": "not_started"}, "page": {"events": [], "missed": false}
        })
    );
    assert_eq!(next(&mut follower), json!({"heartbeat": true}));

    start_lead(&hub);
    let first = until(&mut follower, |item| item["status"]["phase"] == "live");
    let session = &first["status"]["session"];
    assert_eq!(session["status"], "idle");
    assert_eq!(session["input_blocked"], false);
    assert_eq!(session["model"], "fake/primary");
    assert!(session["started_ms"].is_i64());
    assert!(session["session_id"].is_string());

    hub.fixture("omp", "answer.json", Some(r#""first child""#));
    rpc(&hub, "lead.send", &json!({"text": "first fake turn"}));
    let live = until(&mut follower, |item| message(item, "first child").is_some());
    let number = message(&live, "first child").unwrap();
    assert_eq!(live["status"]["session"]["handle"], session["handle"]);
    assert!(live["status"]["session"]["last_event"].as_u64().unwrap() >= number);

    let mut replay = open(
        &hub,
        r#"{"v":1,"id":42,"method":"lead.events.follow","params":null}"#,
    );
    let replayed = next(&mut replay);
    assert_eq!(message(&replayed, "first child"), Some(number));
    assert_eq!(replayed["status"]["session"]["view"], session["view"]);
    drop(replay);

    rpc(&hub, "lead.stop", &json!({"force": true}));
    until(&mut follower, |item| item["status"]["phase"] == "stopped");
    rpc(&hub, "lead.start", &json!({"fresh": true}));
    let second = until(&mut follower, |item| item["status"]["phase"] == "live");
    let replacement = &second["status"]["session"];
    assert_ne!(replacement["handle"], session["handle"]);
    assert_ne!(replacement["view"], session["view"]);
    assert_ne!(replacement["session_id"], session["session_id"]);
    assert_eq!(second["page"]["events"], json!([]));

    hub.fixture("omp", "answer.json", Some(r#""second child""#));
    rpc(&hub, "lead.send", &json!({"text": "second fake turn"}));
    let next_child = until(&mut follower, |item| {
        assert_eq!(message(item, "first child"), None, "{item}");
        message(item, "second child").is_some()
    });
    assert_eq!(
        next_child["status"]["session"]["handle"],
        replacement["handle"]
    );
    assert!(hub.stop().success());
    while follower.read_line(&mut String::new()).unwrap() != 0 {}
}

#[test]
fn lead_event_follow_reports_eviction_and_catches_up_across_wire_bounded_pages() {
    let mut hub = hub();
    hub.fixture("omp", "ask", Some(""));
    let markers = (0..270).map(|i| format!("tail-{i}")).collect::<Vec<_>>();
    let dialogs = (0..14).map(|i| format!("dialog-{i}")).collect::<Vec<_>>();
    // Each output frame fits the OMP RPC limit. Together the retained dialogs cannot fit one line.
    let large = "\n".repeat(48 * 1024);
    let mut frames = String::new();
    for text in &markers {
        writeln!(
            frames,
            "{}",
            json!({"type": "message_end", "message": {
                "role": "assistant", "content": [{"type": "text", "text": text}]
            }})
        )
        .unwrap();
    }
    for title in &dialogs {
        writeln!(
            frames,
            "{}",
            json!({"type": "extension_ui_request", "id": "burst-dialog",
                "method": "confirm", "title": title, "message": large
            })
        )
        .unwrap();
    }
    // The fake appends the final newline when it emits ask.json.
    write!(
        frames,
        "{}",
        json!({"type": "message_end", "message": {
            "role": "assistant", "content": [{"type": "text", "text": "tail-end"}]
        }})
    )
    .unwrap();
    hub.fixture("omp", "ask.json", Some(&frames));
    hub.start();
    start_lead(&hub);
    let before = rpc(&hub, "lead.status", &Value::Null)["session"]["last_event"]
        .as_u64()
        .unwrap();
    rpc(&hub, "lead.send", &json!({"text": "ASK for replay burst"}));
    let last = before + 1 + u64::try_from(markers.len() + dialogs.len()).unwrap() + 1;
    hub.until(Duration::from_secs(8), || {
        let status = rpc(&hub, "lead.status", &Value::Null);
        (status["session"]["last_event"] == last).then_some(())
    });

    let mut follower = open(
        &hub,
        r#"{"v":1,"id":42,"method":"lead.events.follow","params":{}}"#,
    );
    let mut cursor = last - 256;
    let mut seen = Vec::new();
    let mut gap = true;
    while cursor < last {
        let item = next(&mut follower);
        assert_eq!(item["status"]["session"]["last_event"], last);
        assert_eq!(item["page"]["missed"], gap);
        gap = false;
        let events = item["page"]["events"].as_array().unwrap();
        assert!(!events.is_empty());
        for row in events {
            cursor += 1;
            assert_eq!(row[0], cursor);
            let value = if row[1]["kind"] == "dialog_opened" {
                assert_eq!(row[1]["dialog"]["message"], large);
                &row[1]["dialog"]["title"]
            } else {
                &row[1]["text"]
            };
            seen.push(value.as_str().unwrap().to_owned());
        }
    }
    let expected = markers
        .into_iter()
        .chain(dialogs)
        .chain(["tail-end".into()])
        .collect::<Vec<_>>();
    assert_eq!(seen, expected[expected.len() - 256..]);
    assert!(hub.stop().success());
}

/// A streamed reply shows on the live page as one transient draft of its visible text, which the
/// final numbered message settles by `draft_id`; nothing private rides along and a replay from an
/// older cursor never carries it.
#[test]
fn lead_event_follow_previews_the_streamed_reply_until_the_final_message_settles_it() {
    let mut hub = hub();
    hub.fixture("omp", "ask", Some(""));
    let update = |event: Value| {
        json!({"type": "message_update", "messageId": "msg-1",
            "message": {"role": "assistant"}, "assistantMessageEvent": event})
    };
    let frames = [
        json!({"type": "message_start", "messageId": "msg-1", "message": {"role": "assistant", "content": []}}),
        update(json!({"type": "thinking_delta", "contentIndex": 0, "delta": "PRIVATE-THOUGHT"})),
        update(json!({"type": "text_start", "contentIndex": 1, "block": {"type": "text"}})),
        update(json!({"type": "text_delta", "contentIndex": 1, "delta": "한글 🌱 "})),
        update(json!({"type": "toolcall_delta", "contentIndex": 2, "delta": "PRIVATE-TOOL"})),
        update(json!({"type": "text_delta", "contentIndex": 1, "delta": "partial"})),
        json!({"type": "extension_ui_request", "id": "d1", "method": "form",
            "html": "<form><fieldset><legend>Pick</legend><label><input type=\"radio\" name=\"color\" value=\"Blue\" checked> Blue</label></fieldset></form>"}),
    ];
    let frames = frames.map(|f| f.to_string()).join("\n");
    hub.fixture("omp", "ask.json", Some(&frames));
    hub.start();
    start_lead(&hub);
    let mut follower = open(&hub, FOLLOW);
    until(&mut follower, |item| item["status"]["phase"] == "live");
    rpc(
        &hub,
        "lead.send",
        &json!({"text": "ASK with a streamed reply"}),
    );
    // Once the dialog is open the stream is quiet and the draft holds all text so far.
    let live = until(&mut follower, |item| {
        item["status"]["session"]["status"] == "blocked"
            && item["draft"]["text"] == "한글 🌱 partial"
    });
    assert_eq!(live["draft"], json!({"id": 1, "text": "한글 🌱 partial"}));
    let wire = live.to_string();
    assert!(
        !wire.contains("PRIVATE") && !wire.contains("message_update"),
        "{wire}"
    );

    // A new follower's page that reaches the latest event carries the same draft.
    let mut replay = open(&hub, FOLLOW);
    let caught_up = until(&mut replay, |item| {
        let latest = &item["status"]["session"]["last_event"];
        item["page"]["events"]
            .as_array()
            .and_then(|rows| rows.last())
            .is_some_and(|row| &row[0] == latest)
    });
    assert_eq!(caught_up["draft"], live["draft"]);
    drop(replay);

    let answered = hub.cli(&["lead", "answer", "d1", r#"{"data":{"color":"Blue"}}"#]);
    assert!(answered.status.success(), "{answered:?}");
    let settled = until(&mut follower, |item| message(item, "picked Blue").is_some());
    let row = settled["page"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row[1]["text"] == "picked Blue")
        .unwrap();
    assert_eq!(row[1]["draft_id"], 1);
    let rows = settled["page"]["events"].as_array().unwrap();
    if rows.last().unwrap()[0] == settled["status"]["session"]["last_event"] {
        assert_eq!(settled.get("draft"), None, "{settled}");
    }
    assert!(!settled["page"]["events"].to_string().contains("PRIVATE"));
    assert!(hub.stop().success());
}

#[test]
fn lead_event_follow_refuses_session_peers_and_nonempty_params() {
    let mut hub = hub();
    hub.fixture(
        "omp",
        "child",
        Some(
            r#"python3 - <<'PY'
import os, socket
with socket.socket(socket.AF_UNIX) as s:
    s.settimeout(5)
    s.connect(os.environ['CATALY_SOCKET'])
    s.sendall(b'{"v":1,"id":42,"method":"lead.events.follow"}\n')
    print(s.makefile().readline(), end='')
PY
"#,
        ),
    );
    hub.start();
    start_lead(&hub);
    let out = hub.root.join("bin/omp-data/child.out");
    let peer: Value = hub.until(Duration::from_secs(8), || {
        serde_json::from_slice(&std::fs::read(&out).ok()?).ok()
    });
    assert_eq!(peer["err"]["code"], "rejected", "{peer}");
    assert!(
        peer["err"]["message"].as_str().unwrap().contains("(lead)"),
        "{peer}"
    );

    let token = hub.request(r#"{"v":1,"id":42,"method":"lead.events.follow","launch":"unplaced"}"#);
    assert_eq!(token["err"]["code"], "rejected", "{token}");
    assert!(
        token["err"]["message"]
            .as_str()
            .unwrap()
            .contains("(unplaced)"),
        "{token}"
    );
    for params in [
        json!({"after": 0}),
        json!([]),
        json!(false),
        json!(0),
        json!(""),
    ] {
        let reply = hub.request(
            &json!({"v": 1, "id": 42, "method": "lead.events.follow", "params": params})
                .to_string(),
        );
        assert_eq!(reply["err"]["code"], "bad_request", "{params}: {reply}");
    }
    assert!(hub.stop().success());
}
