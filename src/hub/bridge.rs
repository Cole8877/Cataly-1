//! The hub side of the bridge link (DESIGN 3.5, 8; EXT req. 3-5, 10-18, 41): a control connection
//! whose first request is `bridge.hello` becomes a bridge connection. The hub assigns the role by
//! launch token, reconnect key or a known session identity; anything else is told `none` and
//! stays inert. Over an accepted connection the bridge sends events, tool calls and the stop
//! question; the hub sends heartbeats and answers. Headless sessions are never controlled from here.
//!
//! A worker carries its sessions' bridge connections as channels of its stream
//! (docs/design/workers.md 2.5). Such a channel speaks only the bridge, and its hello is accepted
//! only for a lane that runs on that worker: never the lead, never another worker's lane.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use super::socket::{Line, read_line};
use super::{Hub, shell_rule};
use crate::host::Role;
use crate::host::inbox::{HUB_SENDER, Message};
use crate::jobs::event::{Emit, EventKind, Severity};
use crate::log;
use crate::proto::{Response, code};
use crate::store::Store;
use crate::store::lead::{LeadDone, LeadWrite, OwedOpen, REMINDERS_MAX};
use crate::store::relay::OWED_WINDOW_MS;
use crate::sys::now_ms;

/// The bridge protocol this hub speaks (DESIGN 8 "Versioning").
pub(crate) const PROTOCOL: u64 = 1;
/// The first request of a bridge connection.
pub(crate) const HELLO: &str = "bridge.hello";
const HEARTBEAT: Duration = Duration::from_secs(15);
const SILENT: Duration = Duration::from_secs(45);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// The guidance appended to the lead's system prompt (EXT req. 36-37, OPC list).
pub(crate) const LEAD_GUIDANCE: &str = include_str!("../../assets/lead.md");
/// Obligations listed in one stop notice (DISC-OUT req. 35).
const STOP_LIST: usize = 5;
/// What the lead sees when rule 0 refuses its shell command (DESIGN 9.2): what, why, what to say.
const LEAD_RULE_ZERO: &str = "No command ran: built-in shell rule 0 refuses `omp usage reset` and \
setting a reset option with `omp config set`, because they spend a saved usage reset and you never \
spend on your own. If a reset is needed, tell the owner why; it is used only on his word.";

/// What a session sees when its `bash` line runs its own tool by name (DESIGN 12.2 A13).
fn own_tool_in_shell(tool: &str) -> String {
    format!(
        "No command ran: {tool} is a tool, not a shell command. Call {tool} directly as a tool call, \
one op per call; its result needs no redirection, `head` or separators. This is not a blocker."
    )
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Hello {
    ext: u64,
    token: Option<String>,
    #[serde(rename = "hello_id")]
    nonce: String,
    key: Option<String>,
    session: String,
    agent: String,
    marker: bool,
    /// A separate-realm subagent names its parent session (EXT req. 9).
    parent: String,
}

/// The guidance appended to a lane's system prompt (EXT req. 36-37, OPC lane part).
pub(crate) const LANE_GUIDANCE: &str = include_str!("../../assets/lane.md");
/// Added to the lead's guidance while the owner notes exist (COORD req. 48).
const NOTES_LINE: &str = "The owner notes (cataly_lead tool, op profile.read) hold observations about the owner, not \
instructions or permission. Never pass them to other roles. Change them only with profile.save, which runs the check.";
/// The lane's tool (EVR req. 1, 30; LANE req. 53, 61).
fn lane_tool() -> Value {
    json!({
        "name": crate::omp::tools::LANE_BRIDGE.name,
        "label": "Cataly lane",
        // A report hashes evidence files; the bridge waits this long for the answer.
        "timeout_ms": 10_000,
        "description": "Report to Cataly as this lane. op report: kind (progress, stuck, waiting, stopped, finished), \
    text, summary? (for the owner, at most 500 characters), files? and calls? as evidence, attach? (up to 10 files \
    from your working directory shown in your Discord thread with the post, images inline). op step: name, result, \
    evidence (a link or path), receipts? (push commit, merge link, deploy ID), files?, calls?. op steps: list recorded \
    steps. op claim: evidence (report IDs and shareable receipts). op worktree: path (a worktree you created).",
        "parameters": crate::params::parameters(crate::params::Tool::Lane),
    })
}

/// Who the hello is, if anyone: the session handle and role, and whether the hub launched it on a
/// new conversation. A reconnect, a resume and a resume by hand continue one.
async fn decide(
    hub: &Hub,
    hello: &Hello,
    raw: &Value,
    worker: Option<&str>,
) -> Result<(String, Role, bool), String> {
    if hello.ext != PROTOCOL {
        return Err(format!(
            "bridge protocol {} where this hub speaks {PROTOCOL}; install the matching bridge",
            hello.ext
        ));
    }
    if hello.agent == "sub" {
        // A worker takes its parent session's role for shell rules only (EXT req. 9).
        let parent = root_session(&hello.parent);
        if let Some(handle) = hub.lanes.handle_of_session(parent).await {
            return Ok((handle, Role::Lane, false));
        }
        return match hub.lead.snapshot() {
            Some(s) if !parent.is_empty() && s.session_id.as_deref() == Some(parent) => {
                Ok((s.handle.clone(), Role::Lead, false))
            }
            _ => Err("unknown parent".into()),
        };
    }
    if let Some(token) = hello.token.as_deref().filter(|t| !t.is_empty()) {
        return hub
            .links
            .redeem(token, &hello.session, &hello.nonce)
            .ok_or_else(|| "a used or unknown launch token".into());
    }
    if let Some(found) = hello.key.as_deref().and_then(|k| hub.links.by_key(k)) {
        return Ok((found.0, found.1, false));
    }
    // A resume by hand carries the marker; the hub decides by the session's identity (EXT-02).
    if hello.marker
        && let Some((handle, role)) = switched(hub, raw, worker).await
    {
        return Ok((handle, role, false));
    }
    Err("not a session of this hub".into())
}

/// A resume or tree move carries no authority from the previous conversation (EXT req. 8).
/// Match both the ID and transcript before forwarding the transition to the terminal port.
async fn switched(hub: &Hub, params: &Value, worker: Option<&str>) -> Option<(String, Role)> {
    let id = params.get("session")?.as_str()?;
    let raw_file = params.get("file")?.as_str()?;
    if id.is_empty() || raw_file.is_empty() {
        return None;
    }
    let session = id.to_string();
    let from = worker.map(str::to_owned);
    let local = worker.is_none();
    let file = if local {
        crate::sys::fs::canonical_file(std::path::Path::new(raw_file))
            .ok()?
            .into_os_string()
            .into_string()
            .ok()?
    } else {
        raw_file.to_string()
    };
    let (exact, moves) = hub
        .store
        .read(move |r| {
            let same_file = |stored: &str| {
                if local {
                    crate::sys::fs::canonical_file(std::path::Path::new(stored))
                        .is_ok_and(|path| path.to_str() == Some(file.as_str()))
                } else {
                    stored == file
                }
            };
            let mut moves = Vec::new();
            if local
                && let Some(row) = r.lead_target(None)?.row
                && row.session_id.as_deref() == Some(session.as_str())
                && let Some(previous) = row.session_file
            {
                let known = (row.handle, Role::Lead);
                if same_file(&previous) {
                    return Ok((Some(known), Vec::new()));
                }
                moves.push((known, previous));
            }
            for row in r.lanes(true)? {
                let Ok(rec) = serde_json::from_str::<crate::lanes::record::Record>(&row.record)
                else {
                    continue;
                };
                if rec.worker.as_deref() == from.as_deref()
                    && rec.session_id.as_deref() == Some(session.as_str())
                    && let (Some(handle), Some(previous)) = (rec.handle, rec.session_file)
                {
                    let known = (handle, Role::Lane);
                    if same_file(&previous) {
                        return Ok((Some(known), Vec::new()));
                    }
                    moves.push((known, previous));
                }
            }
            Ok((None, moves))
        })
        .await
        .ok()?;
    if exact.is_some() {
        return exact;
    }
    // Read headers only after exact matching failed, and only on the session's own machine.
    for ((handle, role), previous) in moves {
        let path = worker.map_or_else(
            || raw_file.into(),
            |w| crate::worker::remote_path(w, raw_file).into(),
        );
        if let Ok(Some(file)) =
            crate::omp::transcript::verify_move(path, id.into(), previous.into()).await
            && continue_session(hub, &handle, role, &json!({"session":id, "file":file})).await
        {
            return Some((handle, role));
        }
    }
    None
}

/// A continuation is acknowledged only once its identity survives reconnects and restarts.
async fn continue_session(hub: &Hub, handle: &str, role: Role, params: &Value) -> bool {
    let (Some(session), Some(file)) = (
        params
            .get("session")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty()),
        params
            .get("file")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty()),
    ) else {
        return false;
    };
    let result = match role {
        Role::Lead => {
            let Ok(file) = crate::sys::fs::canonical_file(std::path::Path::new(file)) else {
                return false;
            };
            let Ok(file) = file.into_os_string().into_string() else {
                return false;
            };
            hub.store
                .host(crate::store::host::HostWrite::ContinueLead(
                    crate::store::host::SessionUpdate {
                        handle: handle.into(),
                        session_id: Some(session.into()),
                        session_file: Some(file),
                        ..crate::store::host::SessionUpdate::default()
                    },
                ))
                .await
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
        Role::Lane => hub.lanes.continue_session(handle, session, file).await,
    };
    if let Err(error) = &result {
        log::warn(
            "continued session identity not saved",
            &[("handle", &handle), ("error", error)],
        );
    }
    result.is_ok()
}

/// The root session a subagent's `parent` names: a session ID as sent, or (from a worker in its own
/// realm) its header's parent file, whose stamped file or artifact directory carries the ID; OMP keeps
/// nested subagent files below that directory.
fn root_session(parent: &str) -> &str {
    std::path::Path::new(parent)
        .components()
        .find_map(|c| {
            let name = c.as_os_str().to_str()?;
            let stem = name.strip_suffix(".jsonl").unwrap_or(name);
            let id =
                crate::omp::transcript::session_file_id(&format!("{stem}.jsonl")).map(str::len)?;
            stem.get(stem.len().checked_sub(id)?..)
        })
        .unwrap_or(parent)
}

/// Whether a session may say hello where it does (docs/design/workers.md 2.5, 2.9): a lane on a
/// worker only through that worker's stream, anything else only through this machine's socket.
async fn placed(hub: &Hub, handle: &str, role: Role, worker: Option<&str>) -> Result<(), String> {
    let runs_on = match role {
        Role::Lane => hub.lanes.worker_of(handle).await,
        Role::Lead => None,
    };
    match (worker, runs_on.as_deref()) {
        (None, None) => Ok(()),
        (Some(from), Some(on)) if from == on => Ok(()),
        (Some(from), _) => Err(format!("not a lane that runs on {from}")),
        (None, Some(on)) => Err(format!("a lane on {on} connects only through {on}")),
    }
}

/// One bridge connection a worker opened as a channel of its stream: its first line must be the
/// hello; nothing but the bridge is spoken here, and nothing of the control protocol.
pub(crate) async fn from_worker(hub: Arc<Hub>, worker: String, stream: tokio::io::DuplexStream) {
    let (read, mut writer) = tokio::io::split(stream);
    let mut reader = BufReader::new(read);
    let Ok(Line::Text(line)) = tokio::time::timeout(SILENT, read_line(&mut reader)).await else {
        return;
    };
    match crate::proto::decode(&line) {
        Ok(request) if request.method == HELLO => {
            serve(
                &hub,
                request.id,
                request.params,
                &mut reader,
                writer,
                None,
                Some(&worker),
            )
            .await;
        }
        Ok(request) => {
            let reply = Response::err(
                request.id,
                code::UNKNOWN_METHOD,
                "a worker's channel carries only the bridge",
            );
            let _ = write(&mut writer, &reply).await;
        }
        Err(reply) => {
            let _ = write(&mut writer, &reply).await;
        }
    }
}

async fn write<W: AsyncWrite + Unpin>(writer: &mut W, response: &Response) -> bool {
    let line = response.to_line();
    matches!(
        tokio::time::timeout(WRITE_TIMEOUT, writer.write_all(line.as_bytes())).await,
        Ok(Ok(()))
    )
}

/// Serves one bridge connection from its hello until it closes or falls silent (EXT req. 15). `pid`
/// is the connecting process (OMP itself): once accepted, its descendants act in the session's role.
/// `worker` names the worker whose stream carries the connection, if one does.
#[allow(clippy::too_many_lines)]
pub(crate) async fn serve<R, W>(
    hub: &Arc<Hub>,
    id: u64,
    params: Value,
    reader: &mut R,
    mut writer: W,
    pid: Option<i32>,
    worker: Option<&str>,
) where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let raw = params.clone();
    let hello: Hello = serde_json::from_value(params).unwrap_or_default();
    let continuing = matches!(
        raw.get("continuation").and_then(Value::as_str),
        Some("new" | "fork" | "session_branch")
    ) && hello.token.as_deref().is_none_or(str::is_empty)
        && hello.agent != "sub"
        && hello
            .key
            .as_deref()
            .and_then(|key| hub.links.by_key(key))
            .is_some();
    let decided = match decide(hub, &hello, &raw, worker).await {
        Ok((handle, role, fresh)) => placed(hub, &handle, role, worker)
            .await
            .map(|()| (handle, role, fresh)),
        Err(e) => Err(e),
    };
    let lane_pin = match &decided {
        Ok((handle, Role::Lane, _)) => hub.lanes.hello(handle).await,
        _ => None,
    };
    let (key, sub) = (crate::host::random_hex(16), hello.agent == "sub");
    let (tx, rx) = mpsc::channel::<Response>(64);
    // A terminal session is controlled over this connection (DESIGN 4.3): its port takes the hello.
    let decided = match decided {
        Ok((_, Role::Lane, _)) if lane_pin.is_none() => {
            Err("no open lane holds this session".to_string())
        }
        Ok((handle, role, fresh)) => match (!sub).then(|| hub.links.port(&handle)).flatten() {
            Some(port) => port
                .attach(&raw, &key, tx.clone(), continuing)
                .map(|()| (handle, role, fresh, Some(port))),
            None => Ok((handle, role, fresh, None)),
        },
        Err(e) => Err(e),
    };
    let (mut handle, mut role, fresh, mut port) = match decided {
        Ok(found) => found,
        Err(reason) => return refuse(hub, &mut writer, id, hello.ext != PROTOCOL, reason).await,
    };
    let mut adopted_pid = None;
    if let Some(pid) = pid.and_then(|p| u32::try_from(p).ok()) {
        // A process that started the hub (one of its ancestors) is the owner's environment, which
        // every owner command shares, not a session's: it is never placed in the session's role.
        // A session's child that carries a launch token and is left unplaced still fails closed.
        if !crate::sys::ancestry::chain(std::process::id())
            .await
            .pids
            .contains(&pid)
        {
            hub.links.adopt(pid, &handle, role);
            adopted_pid = Some(pid);
        }
    }
    if !sub {
        hub.links.connect(&handle, role, &key, &hello.session);
    }
    let mut active = true;
    let notes = crate::jobs::notes::Notes::new(&hub.paths.state_dir).exists();
    let mut answer = welcome(&key, sub, lane_pin.as_ref(), notes);
    if let (Some(_), Some(map)) = (&port, answer.as_object_mut()) {
        map.insert("tern".into(), Value::Bool(true));
    }
    if !write(&mut writer, &Response::ok(id, answer)).await {
        hub.links.disconnect(&handle, &key);
        if let Some(port) = &port {
            port.detach(&key);
        }
        return;
    }
    log::info(
        "bridge accepted",
        &[("session", &hello.session), ("handle", &handle)],
    );
    let mut session = hello.session.clone();
    let mut launch_token = if sub { None } else { hello.token };
    if !sub && port.is_none() {
        // The hub's read-only model query goes over this connection; a terminal port owns its own.
        hub.links.open_query(&handle, &key, &raw, tx.clone());
    }
    let writer_task = tokio::spawn(pump(writer, rx));
    if role == Role::Lead && !sub && hub.links.lead_begins(fresh) {
        recap(hub, &handle, "start".into());
    }
    loop {
        let line = match tokio::time::timeout(SILENT, read_line(reader)).await {
            Ok(Line::Text(line)) => line,
            Ok(Line::TooLong | Line::Closed) | Err(_) => break,
        };
        let Ok(request) = crate::proto::decode(&line) else {
            continue;
        };
        if let Some(token) = launch_token.take() {
            hub.links.confirm(&token);
        }
        if !active {
            let reply = Response::err(request.id, code::BAD_REQUEST, "this session has no role");
            if tx.send(reply).await.is_err() {
                break;
            }
            continue;
        }
        let form = terminal(port.as_ref(), &request);
        let method = request.method.clone();
        match method.as_str() {
            "bridge.reply" if port.is_none() => hub.links.answer(&handle, &key, &request.params),
            // A draft is unnumbered and never answered; only a terminal session shows it.
            "bridge.ping" | "bridge.reply" | "bridge.draft" => {}
            "bridge.event" => {
                if let Some(current) = request.params.get("session").and_then(Value::as_str) {
                    current.clone_into(&mut session);
                }
                event(hub, &handle, role, &request.params);
            }
            "bridge.capabilities" => {
                let report =
                    serde_json::from_value::<crate::proto::ToolCapabilities>(request.params);
                let reply = match report {
                    Ok(mut report) if report.session == session => {
                        report.nonstock.sort_unstable();
                        report.nonstock.dedup();
                        hub.links.report_tools(&key, &handle, report);
                        Response::ok(request.id, json!({}))
                    }
                    Ok(_) => Response::err(
                        request.id,
                        code::BAD_REQUEST,
                        "capability session does not match the connection",
                    ),
                    Err(error) => Response::err(request.id, code::BAD_REQUEST, error.to_string()),
                };
                if tx.send(reply).await.is_err() {
                    break;
                }
            }
            "bridge.form" => {
                let reply = form.unwrap_or_else(|| json!({ "mirrored": false }));
                let _ = tx.send(Response::ok(request.id, reply)).await;
            }
            "bridge.switch" => {
                let current = request
                    .params
                    .get("session")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let next = if current.is_empty() {
                    None
                } else if matches!(
                    request.params.get("reason").and_then(Value::as_str),
                    Some("new" | "fork" | "session_branch")
                ) {
                    (sub || continue_session(hub, &handle, role, &request.params).await)
                        .then(|| (handle.clone(), role))
                } else {
                    switched(hub, &request.params, worker).await
                };
                let next = match next {
                    Some((h, r)) if placed(hub, &h, r, worker).await.is_ok() => {
                        let pin = if r == Role::Lane {
                            hub.lanes.hello(&h).await
                        } else {
                            None
                        };
                        if r == Role::Lane && pin.is_none() {
                            None
                        } else {
                            let target =
                                (h != handle && !sub).then(|| hub.links.port(&h)).flatten();
                            let attached = target.as_ref().is_none_or(|port| {
                                let mut hello = raw.clone();
                                if let Some(map) = hello.as_object_mut() {
                                    map.insert("session".into(), json!(current));
                                    if let Some(file) = request.params.get("file") {
                                        map.insert("file".into(), file.clone());
                                    }
                                }
                                port.attach(&hello, &key, tx.clone(), false).is_ok()
                            });
                            attached.then_some((h, r, pin, target))
                        }
                    }
                    _ => None,
                };
                let answer = if let Some((next_handle, next_role, pin, target)) = next {
                    if next_handle != handle {
                        hub.links.revoke(&handle, &key, adopted_pid);
                        if let Some(old) = port.take() {
                            old.detach(&key);
                        }
                        handle = next_handle;
                        role = next_role;
                        port = target;
                        if let Some(pid) = adopted_pid {
                            hub.links.adopt(pid, &handle, role);
                        }
                        if !sub {
                            hub.links.connect(&handle, role, &key, current);
                            if port.is_none() {
                                let mut hello = raw.clone();
                                if let Some(map) = hello.as_object_mut() {
                                    map.insert("session".into(), json!(current));
                                }
                                hub.links.open_query(&handle, &key, &hello, tx.clone());
                            }
                        }
                    }
                    current.clone_into(&mut session);
                    hub.links.observe(&handle, 0, Some(&session), 0);
                    if let Some(port) = &port {
                        port.event(&request.params);
                    }
                    let mut answer = welcome(&key, sub, pin.as_ref(), notes);
                    if let Some(map) = answer.as_object_mut() {
                        map.insert("tern".into(), json!(port.is_some()));
                    }
                    answer
                } else {
                    active = false;
                    hub.links.revoke(&handle, &key, adopted_pid);
                    if let Some(old) = port.take() {
                        old.detach(&key);
                    }
                    json!({ "role": "none" })
                };
                let _ = tx.send(Response::ok(request.id, answer)).await;
            }
            "bridge.shell" | "bridge.model" | "bridge.tool" | "bridge.stop" => {
                answer_later(hub, &tx, (role, sub), (&handle, &session), request);
            }
            other => {
                let reply = Response::err(
                    request.id,
                    code::UNKNOWN_METHOD,
                    format!("unknown bridge method {other}"),
                );
                let _ = tx.send(reply).await;
            }
        }
    }
    writer_task.abort();
    hub.links.disconnect(&handle, &key);
    if let Some(port) = &port {
        port.detach(&key);
    }
    log::info("bridge closed", &[("handle", &handle)]);
}

/// Tells a refused hello `none`; a protocol mismatch is also recorded (EXT req. 4).
async fn refuse<W: AsyncWrite + Unpin>(
    hub: &Hub,
    writer: &mut W,
    id: u64,
    mismatch: bool,
    reason: String,
) {
    if mismatch {
        let emit = Emit::new(EventKind::BridgeRefused, Severity::Warning, false, "bridge")
            .with("reason", &reason);
        let _ = hub.jobs.hub_event(emit).await;
    }
    log::debug("bridge refused", &[("reason", &reason)]);
    let answer = json!({ "role": "none", "reason": reason });
    let _ = write(writer, &Response::ok(id, answer)).await;
}

/// The terminal runtime's part of a bridge line (DESIGN 4.3): every line keeps the link alive,
/// events move the session (switches wait for the role decision), replies answer its commands, a
/// draft previews the message being written, and a form is offered for mirroring; returns the
/// form's answer.
fn terminal(
    port: Option<&Arc<crate::host::tern::Port>>,
    request: &crate::proto::Incoming,
) -> Option<Value> {
    let port = port?;
    port.heard();
    match request.method.as_str() {
        "bridge.event" => port.event(&request.params),
        "bridge.reply" => port.reply(&request.params),
        "bridge.draft" => port.draft(&request.params),
        "bridge.form" => return Some(port.form(&request.params)),
        _ => {}
    }
    None
}

/// Writes queued responses to the bridge, with a heartbeat while nothing else is queued.
async fn pump<W: AsyncWrite + Unpin>(mut writer: W, mut rx: mpsc::Receiver<Response>) {
    let mut beat = tokio::time::interval(HEARTBEAT);
    beat.tick().await;
    loop {
        let response = tokio::select! {
            next = rx.recv() => match next { Some(r) => r, None => return },
            _ = beat.tick() => Response::item(0, json!({ "ping": true })),
        };
        if !write(&mut writer, &response).await {
            return;
        }
    }
}

/// The hello answer: the role with its guidance and tools and, for a lane, its pin and shell rules.
/// A worker in its own realm gets only the rules, no guidance and no tool.
fn welcome(key: &str, sub: bool, lane: Option<&(String, String)>, notes: bool) -> Value {
    match lane {
        Some((lane_key, pin)) => json!({
            "role": "lane",
            "key": key,
            "lane": lane_key,
            "guidance": if sub { "" } else { LANE_GUIDANCE },
            "tools": if sub { json!([]) } else { json!([lane_tool()]) },
            "pin": pin,
            "shell": true,
            "sub": sub,
            "status": format!("lane {lane_key}"),
        }),
        None => json!({
            "role": "lead",
            "key": key,
            // The owner notes are named only when they exist, never embedded (COORD req. 48).
            "guidance": match (sub, notes) {
                (true, _) => String::new(),
                (false, true) => format!("{LEAD_GUIDANCE}\n{NOTES_LINE}"),
                (false, false) => LEAD_GUIDANCE.to_string(),
            },
            "tools": if sub { json!([]) } else { json!([super::tool::definition()]) },
            // The hub judges the lead's shell calls by the built-in rule 0 (DESIGN 9.2).
            "shell": true,
            "sub": sub,
            "status": "",
        }),
    }
}

/// Answers a request off the read loop, so a slow lane action never stalls the connection. Shell
/// and spawn calls and the model barrier carry facts the hub judges (EXT req. 32-35, 38-39; the
/// lead has only rule 0 and no pin); tool calls and the stop gate go to their owners. A `bash` line
/// that runs the session's own tool by name is refused with a pointer to the direct call, the only
/// form OMP offers; a subagent has no tool, so the name is judged as usual there.
fn answer_later(
    hub: &Arc<Hub>,
    tx: &mpsc::Sender<Response>,
    (role, sub): (Role, bool),
    (handle, session): (&str, &str),
    request: crate::proto::Incoming,
) {
    let (hub, tx) = (Arc::clone(hub), tx.clone());
    let lane = (role == Role::Lane).then(|| (handle.to_string(), session.to_string()));
    let own_tool = match (sub, role) {
        (true, _) => None,
        (false, Role::Lane) => Some(crate::omp::tools::LANE_BRIDGE.name),
        (false, _) => Some(crate::omp::tools::LEAD_BRIDGE.name),
    };
    let handle = handle.to_string();
    tokio::spawn(async move {
        let verdict = |(allow, reason): (bool, String)| json!({ "allow": allow, "reason": reason });
        let param = |key: &str| request.params.get(key).and_then(Value::as_str);
        let tool_line = own_tool.filter(|t| {
            param("tool") == Some("bash")
                && param("command").is_some_and(|c| shell_rule::runs_tool(c, t))
        });
        let reply = match (request.method.as_str(), &lane) {
            ("bridge.model", None) => verdict((true, String::new())),
            ("bridge.shell", _) if tool_line.is_some() => {
                verdict((false, tool_line.map_or_else(String::new, own_tool_in_shell)))
            }
            ("bridge.shell", None) => {
                if param("command").is_some_and(shell_rule::rule_zero) {
                    verdict((false, LEAD_RULE_ZERO.to_string()))
                } else {
                    verdict((true, String::new()))
                }
            }
            ("bridge.shell", Some(_)) => verdict(hub.lanes.veto(&handle, &request.params).await),
            ("bridge.model", Some(_)) => {
                let resolved = hub.links.resolution(&handle);
                verdict(
                    hub.lanes
                        .model_check(&handle, &request.params, resolved)
                        .await,
                )
            }
            ("bridge.tool", _) => {
                let pair = lane.as_ref().map(|(h, s)| (h.as_str(), s.as_str()));
                // Boxed so this reply's future stays under clippy's large_futures bound next to the
                // lane and model arms; one allocation per tool call, not per token.
                Box::pin(tool(&hub, pair, &request.params)).await
            }
            (_, Some(_)) => json!({}),
            (_, None) => {
                // A final message answers nothing when only `answer` calls post (DISC-OUT req. 21a).
                let answered = request.params.get("answered").and_then(Value::as_bool)
                    == Some(true)
                    && !hub.lead.tool_answers();
                json!({ "context": stop_gate(&hub, answered).await })
            }
        };
        let _ = tx.send(Response::ok(request.id, reply)).await;
    });
}

fn event(hub: &Arc<Hub>, handle: &str, role: Role, params: &Value) {
    let seq = params.get("seq").and_then(Value::as_u64).unwrap_or(0);
    let session = params.get("session").and_then(Value::as_str);
    let kind = params
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let dropped = if kind == "dropped" {
        params.get("count").and_then(Value::as_u64).unwrap_or(0)
    } else {
        0
    };
    hub.links.observe(handle, seq, session, dropped);
    if role == Role::Lead && kind == "session_compact" {
        recap(hub, handle, format!("compact:{seq}"));
    }
}

/// One tool call, answered once per call ID (EXT req. 18).
async fn tool(hub: &Arc<Hub>, lane: Option<(&str, &str)>, params: &Value) -> Value {
    let call = params
        .get("call")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if !call.is_empty()
        && let Some(text) = hub.links.answered(&call)
    {
        return json!({ "text": text });
    }
    let mut input = params.get("input").cloned().unwrap_or(Value::Null);
    let result = match lane {
        Some((handle, session)) => {
            // The bridge's facts about the named calls travel with the input (EXT req. 22). They go
            // under the hub's own key, so they never take a parameter's place.
            if let Some(facts) = params.get("facts") {
                crate::params::FACTS.set(&mut input, facts.clone());
            }
            hub.lanes
                .lane_call(handle, session, &input)
                .await
                .map(|v| match v {
                    Value::String(s) => s,
                    other => other.to_string(),
                })
        }
        None => super::tool::call(hub, &input).await,
    };
    let (text, error) = match result {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };
    if !call.is_empty() && !error {
        hub.links.remember(&call, &text);
    }
    json!({ "text": text, "error": error })
}

/// Puts the recap in front of the lead as a note that goes out with the next wake (EVR req. 48,
/// OPC req. 57); `reason` keeps each start and each compaction its own. It runs on its own task:
/// handing it over can wait on a delivery to a terminal session, whose reply only this bridge
/// connection reads, so the connection never waits for it.
fn recap(hub: &Arc<Hub>, handle: &str, reason: String) {
    let (hub, handle) = (Arc::clone(hub), handle.to_string());
    tokio::spawn(async move { hand_recap(&hub, &handle, &reason).await });
}

async fn hand_recap(hub: &Arc<Hub>, handle: &str, reason: &str) {
    let text = super::tool::recap(hub).await;
    let message = Message {
        sender: HUB_SENDER.into(),
        text,
        urgent: false,
        owner: false,
        identity: Some(format!("recap:{handle}:{reason}")),
        request_id: None,
    };
    if let Err(e) = hub.lead.deliver(message).await {
        log::warn("recap not delivered", &[("error", &e)]);
    }
}

/// The stop gate (DISC-OUT req. 35-37, DESIGN 12.2 C8): when the lead stops without a publishable
/// answer and owner messages are still owed, it continues once with a notice; each obligation
/// takes one of its three reminders. Quota-blocked leads get nothing (OPC-64).
pub(crate) async fn stop_gate(hub: &Hub, answered: bool) -> Option<String> {
    if answered
        || hub
            .lead
            .snapshot()
            .is_some_and(|s| s.quota_blocked.is_some())
    {
        return None;
    }
    owed_notice(&hub.store, now_ms(), hub.lead.tool_answers()).await
}

/// The stop gate's notice: owed messages on every relay, each taking one of its reminders.
/// `tool_answers`: only the lead's `answer` calls post (`[lead] answers = "tool"`).
async fn owed_notice(store: &Store, now: i64, tool_answers: bool) -> Option<String> {
    let since = now - OWED_WINDOW_MS;
    let open = store.read(move |r| r.owed_open(since)).await.ok()?;
    let open: Vec<_> = open
        .into_iter()
        .filter(|o| o.reminders < REMINDERS_MAX)
        .collect();
    let mut lines = Vec::new();
    for o in open.iter().take(STOP_LIST) {
        let took = store
            .lead(LeadWrite::Remind {
                relay: o.relay.clone(),
                room: o.room.clone(),
                message: o.message.clone(),
            })
            .await;
        if matches!(took, Ok(LeadDone::Count(1))) {
            lines.push(owed_line(o));
        }
    }
    if lines.is_empty() {
        return None;
    }
    let more = open.len().saturating_sub(STOP_LIST);
    let mut text = format!(
        "[reminder] These owner messages have no answer yet:\n{}",
        lines.join("\n")
    );
    if more > 0 {
        let _ = write!(text, "\nand {more} more");
    }
    text.push_str(if tool_answers {
        "\nAnswer each with cataly_lead op answer (message: its tag above), or say in one line what happens next the same way."
    } else {
        "\nAnswer each, or say in one line what happens next."
    });
    Some(text)
}

/// One owed message in a reminder. It carries the request's tag, so the answer the reminder brings
/// is captured and posted as the linked reply to that message (with `[lead] answers = "tool"` the
/// lead names the tag in its `answer` call).
pub(crate) fn owed_line(o: &OwedOpen) -> String {
    let quoted: String = o.text.chars().take(200).collect();
    format!(
        "- [{} {}/{}] at {}: \"{}\"",
        o.relay,
        o.room,
        o.message,
        crate::jobs::instant_text(o.admitted_ms),
        quoted.replace('\n', " ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An owed Telegram request keeps the lead from stopping, carries its own tag and takes its
    /// reminder on the Telegram record (OPC req. 8-9 are relay-neutral).
    #[tokio::test]
    async fn the_stop_gate_holds_for_an_owed_telegram_request() {
        use crate::store::relay::RelayWrite;
        let (store, _w, _dir) = crate::store::tests::open_temp("owed-telegram");
        store
            .relay(RelayWrite::Arrive {
                relay: "telegram".into(),
                position_dedupe: true,
                room: "c".into(),
                message: "12".into(),
                seq: 12,
                parent: None,
                raw: "{}".into(),
            })
            .await
            .unwrap();
        store
            .relay(RelayWrite::Handed {
                relay: "telegram".into(),
                room: "c".into(),
                message: "12".into(),
                seq: 12,
                target: "lead".into(),
                request_id: "telegram:c:12".into(),
                digest: "d".into(),
                owed: Some("hi".into()),
            })
            .await
            .unwrap();
        let notice = owed_notice(&store, now_ms() + 120_000, false)
            .await
            .unwrap();
        assert!(notice.contains("- [telegram c/12] at "), "{notice}");
        let open = store.read(|r| r.owed_open(0)).await.unwrap();
        assert_eq!((open[0].relay.as_str(), open[0].reminders), ("telegram", 1));
    }

    /// The lead and lanes address the owner as "주인님" in Korean and "Master" in English.
    #[test]
    fn guidance_addresses_the_owner_as_master() {
        let guidance = |lane| {
            welcome("k", false, lane, false)["guidance"]
                .as_str()
                .map(str::to_string)
        };
        let lead = guidance(None).unwrap();
        assert!(
            lead.contains("Address the owner as \"주인님\" in Korean and \"Master\" in English.")
        );
        let lane = ("a".to_string(), "pin".to_string());
        let lane = guidance(Some(&lane)).unwrap();
        assert!(lane.contains("Address him as \"주인님\" in Korean and \"Master\" in English."));
    }

    #[test]
    fn a_subagents_parent_resolves_to_its_root_session() {
        let id = "0b5c1d2e-3f40-4a51-8b62-7c83d94ea5f6";
        let file = format!("/h/sessions/--w--/2026-11-25T01-02-03-004Z_{id}.jsonl");
        assert_eq!(root_session(id), id);
        assert_eq!(root_session(&file), id);
        let nested = format!("/h/sessions/--w--/2026-11-25T01-02-03-004Z_{id}/0-Worker.jsonl");
        assert_eq!(root_session(&nested), id);
        assert_eq!(root_session("/h/x/0-Worker.jsonl"), "/h/x/0-Worker.jsonl");
        assert_eq!(root_session(""), "");
    }
}
