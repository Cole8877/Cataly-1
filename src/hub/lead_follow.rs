//! The owner's Lead event stream. The runtime ring is the replay buffer; notifications only wake
//! the reader, so a slow connection holds no growing queue and detects overwritten events.

use std::io::{self, Write as _};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, sleep_until};

use super::Hub;
use super::dispatch::{Authority, owner_refusal};
use crate::host::draft::Draft;
use crate::host::hosted::{Hosted, Hosting};
use crate::host::lead::{Lead, Phase};
use crate::host::{Control, EventPage, EventView, SessionEvent, Snapshot, Status};
use crate::proto::{MAX_LINE, Response, VERSION, code, method};

const HEARTBEAT: Duration = Duration::from_secs(4);
/// More text for the same draft is sent at most this often; a new draft or its end at once.
const DRAFT_EVERY: Duration = Duration::from_millis(100);

#[derive(PartialEq, Eq, Serialize)]
struct StatusView {
    phase: Phase,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<SessionView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notice: Option<String>,
}

#[derive(PartialEq, Eq, Serialize)]
struct SessionView {
    handle: String,
    session_id: Option<String>,
    view: u64,
    started_ms: i64,
    status: Status,
    input_blocked: bool,
    model: Option<String>,
    last_event: u64,
}

impl SessionView {
    fn from_snapshot(snapshot: &Snapshot, last_event: u64) -> Self {
        Self {
            handle: snapshot.handle.clone(),
            session_id: snapshot.session_id.clone(),
            view: snapshot.view,
            started_ms: snapshot.started_ms,
            status: snapshot.status,
            input_blocked: snapshot.input_blocked,
            model: snapshot.model.clone(),
            last_event,
        }
    }
}

struct Child {
    session: Arc<Hosting>,
    states: watch::Receiver<Arc<Snapshot>>,
    events: broadcast::Receiver<(u64, SessionEvent)>,
    drafts: watch::Receiver<()>,
    after: u64,
}

impl Child {
    fn new(session: Arc<Hosting>) -> Self {
        let states = session.states();
        let events = session.subscribe();
        let drafts = session.drafts();
        Self {
            session,
            states,
            events,
            drafts,
            after: 0,
        }
    }

    fn read(&mut self) -> EventView {
        // Mark state seen and discard superseded wakeups *before* reading the ring. Events that
        // arrive after this read will still wake the next look, even while a page is being sent.
        self.states.borrow_and_update();
        self.drafts.borrow_and_update();
        self.events = self.events.resubscribe();
        self.session.event_view(self.after)
    }

    async fn changed(child: Option<&mut Self>) {
        let Some(child) = child else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = child.states.changed() => {}
            _ = child.events.recv() => {}
            _ = child.drafts.changed() => {}
        }
    }
}

pub(super) struct Request<'a> {
    pub(super) id: u64,
    pub(super) params: &'a Value,
    pub(super) caller: &'a Authority,
}

pub(super) trait Output: Send {
    fn write_line(&mut self, line: String) -> impl Future<Output = bool> + Send;
}

/// Both transports use the same owner check, validation and serialized pages. The sink receives
/// a complete JSON line, including its socket framing newline.
pub(super) async fn serve(
    hub: &Hub,
    request: Request<'_>,
    disconnected: impl Future<Output = ()> + Send,
    out: &mut impl Output,
) {
    let Request { id, params, caller } = request;
    if let Some(reply) = owner_refusal(id, method::LEAD_EVENTS_FOLLOW, caller) {
        out.write_line(reply.to_line()).await;
        return;
    }
    if !params.is_null() && !params.as_object().is_some_and(serde_json::Map::is_empty) {
        let reply = Response::err(
            id,
            code::BAD_REQUEST,
            "expected an empty object or null params",
        );
        out.write_line(reply.to_line()).await;
        return;
    }
    let mut stop = hub.shutdown.clone();
    if *stop.borrow_and_update() {
        return;
    }
    tokio::select! {
        biased;
        _ = stop.changed() => {}
        () = disconnected => {}
        () = follow(&hub.lead, id, out) => {}
    }
}

/// The draft the client holds, and when more text for it may go.
#[derive(Default)]
struct Preview {
    /// The draft sent with the latest page that reached the latest event.
    shown: Option<Draft>,
    due: Option<Instant>,
}

impl Preview {
    /// A new draft, or its end, goes at once; more text for the shown draft is coalesced.
    fn wait(&self, moved: bool, draft: Option<&Draft>) -> Option<Instant> {
        let more_text = self
            .shown
            .as_ref()
            .zip(draft)
            .is_some_and(|(old, new)| old.id == new.id && old != new);
        self.due
            .filter(|due| !moved && more_text && Instant::now() < *due)
    }

    /// Records what a written page told the client about the draft.
    fn sent(&mut self, sent: &Sent, draft: Option<Draft>) {
        if sent.current {
            if draft.is_some() {
                self.due = Some(Instant::now() + DRAFT_EVERY);
            }
            self.shown = draft;
        } else if sent.draft_pending {
            // The client saw the latest event without a draft and cleared it.
            self.shown = None;
        } else if sent.reached {
            // Not even an empty page has room: the draft cannot be shown; do not retry it.
            self.shown = draft;
        }
    }
}

async fn follow(lead: &Lead<Hosted>, id: u64, out: &mut impl Output) {
    let mut changes = lead.changes();
    let mut refresh = true;
    let mut phase = Phase::NotStarted;
    let mut notice = None;
    let mut child: Option<Child> = None;
    let mut previous = None;
    let mut preview = Preview::default();
    let mut idle = Instant::now() + HEARTBEAT;
    loop {
        if refresh || changes.has_changed().unwrap_or_default() {
            changes.borrow_and_update();
            let (next, reason, session) = lead.follow_state();
            notice = if next == Phase::Held {
                Some(lead.held_notice(reason).await)
            } else {
                None
            };
            if changes.has_changed().unwrap_or_default() {
                continue;
            }
            phase = next;
            match session {
                Some(session) => {
                    if child
                        .as_ref()
                        .is_none_or(|old| !Arc::ptr_eq(&old.session, &session))
                    {
                        child = Some(Child::new(session));
                    }
                }
                None => child = None,
            }
            refresh = false;
        }
        let (session, page, draft) = child.as_mut().map_or_else(
            || (None, EventPage::default(), None),
            |child| {
                let view = child.read();
                (
                    Some(SessionView::from_snapshot(&view.snapshot, view.last_event)),
                    view.page,
                    view.draft,
                )
            },
        );
        let status = StatusView {
            phase: phase.clone(),
            session,
            notice: notice.clone(),
        };
        let moved = previous.as_ref() != Some(&status) || !page.events.is_empty() || page.missed;
        let wait = preview.wait(moved, draft.as_ref());
        if wait.is_none() && (moved || draft != preview.shown) {
            let cursor = status
                .session
                .as_ref()
                .zip(child.as_ref())
                .map(|(session, child)| (child.after, session.last_event));
            let Some(mut sent) = page_line(id, &status, page, cursor, draft.as_ref()) else {
                let reply = Response::err(
                    id,
                    code::INTERNAL,
                    "lead stream status exceeds the line limit",
                );
                out.write_line(reply.to_line()).await;
                return;
            };
            if !out.write_line(std::mem::take(&mut sent.line)).await {
                return;
            }
            idle = Instant::now() + HEARTBEAT;
            preview.sent(&sent, draft);
            let more = if let (Some(child), Some(session), Some(consumed)) =
                (child.as_mut(), status.session.as_ref(), sent.consumed)
            {
                child.after = consumed;
                consumed < session.last_event
            } else {
                false
            };
            previous = Some(status);
            if more || sent.draft_pending {
                continue;
            }
        }
        tokio::select! {
            _ = changes.changed() => refresh = true,
            () = Child::changed(child.as_mut()) => {}
            () = sleep_until(wait.unwrap_or(idle)), if wait.is_some() => {}
            () = sleep_until(idle) => {
                let heartbeat = Response::item(id, json!({"heartbeat": true})).to_line();
                if !out.write_line(heartbeat).await {
                    return;
                }
                idle = Instant::now() + HEARTBEAT;
            }
        }
    }
}

struct PageBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl io::Write for PageBytes {
    fn write(&mut self, chunk: &[u8]) -> io::Result<usize> {
        if chunk.len() > self.limit - self.bytes.len() {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let end = self.bytes.len() + chunk.len();
        if end > self.bytes.capacity() {
            let cap = (2 * self.bytes.capacity()).max(end).min(MAX_LINE);
            self.bytes.reserve_exact(cap - self.bytes.len());
        }
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One serialized page and what it covered.
struct Sent {
    line: String,
    /// The cursor after this page.
    consumed: Option<u64>,
    /// The page reached the session's latest event and carries the draft state.
    current: bool,
    /// The page reached the latest event, but its rows left no room for the draft: an empty
    /// page carries it next.
    draft_pending: bool,
    /// The page reached the session's latest event.
    reached: bool,
}

/// Serialize directly into the line, keeping room for the closing fields and newline. If a row
/// overruns the limit, undo it (including its comma) and send the contiguous prefix. A row that
/// cannot fit an empty page instead advances the cursor explicitly as a gap. `cursor` is the
/// reader's position and the session's latest event: only a page that reaches it carries
/// `draft`, which belongs to the latest event and not to an older page. Numbered rows come
/// first; the draft takes only the room they leave.
fn page_line(
    id: u64,
    status: &StatusView,
    page: EventPage,
    cursor: Option<(u64, u64)>,
    draft: Option<&Draft>,
) -> Option<Sent> {
    const COMPLETE: &[u8] = b"],\"missed\":false}";
    const MISSED: &[u8] = b"],\"missed\":true}";
    const END: &[u8] = b"}}\n";
    let mut suffix = if page.missed { MISSED } else { COMPLETE };
    let mut line = PageBytes {
        bytes: Vec::with_capacity(512),
        limit: MAX_LINE - suffix.len() - END.len(),
    };
    write!(line, r#"{{"v":{VERSION},"id":{id},"item":{{"status":"#).ok()?;
    serde_json::to_writer(&mut line, status).ok()?;
    line.write_all(b",\"page\":{\"events\":[").ok()?;
    let mut consumed = None;
    for event in page.events {
        let checkpoint = line.bytes.len();
        if consumed.is_some() && line.write_all(b",").is_err() {
            break;
        }
        match serde_json::to_writer(&mut line, &event) {
            Ok(()) => consumed = Some(event.0),
            Err(error) if error.io_error_kind() == Some(io::ErrorKind::FileTooLarge) => {
                line.bytes.truncate(checkpoint);
                if consumed.is_none() {
                    suffix = MISSED;
                    consumed = Some(event.0);
                }
                break;
            }
            Err(_) => return None,
        }
    }
    let reached = cursor.is_none_or(|(after, last)| consumed.unwrap_or(after) >= last);
    line.limit = MAX_LINE;
    line.write_all(suffix).ok()?;
    let mut current = reached;
    if reached && let Some(draft) = draft {
        let checkpoint = line.bytes.len();
        line.limit = MAX_LINE - END.len();
        let fits = line.write_all(b",\"draft\":").is_ok()
            && match serde_json::to_writer(&mut line, draft) {
                Ok(()) => true,
                Err(error) if error.io_error_kind() == Some(io::ErrorKind::FileTooLarge) => false,
                Err(_) => return None,
            };
        if !fits {
            line.bytes.truncate(checkpoint);
            current = false;
        }
        line.limit = MAX_LINE;
    }
    line.write_all(END).ok()?;
    Some(Sent {
        line: String::from_utf8(line.bytes).ok()?,
        consumed,
        current,
        // An empty page always has room; never retry one that did not.
        draft_pending: reached && !current && consumed.is_some(),
        reached,
    })
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::unwrap_used,
        reason = "fail on malformed test fixtures or wire output"
    )]

    use super::*;

    #[test]
    fn escaped_row_fits_exactly_or_advances_as_gap_when_one_byte_too_long() {
        let status = StatusView {
            phase: Phase::Live,
            session: None,
            notice: None,
        };
        let id = u64::MAX;
        let reply = |text: &str| {
            Response::item(
                id,
                json!({
                    "status": status,
                    "page": {"events": [[10, {
                        "kind": "message", "role": "assistant", "text": text, "truncated": false
                    }]], "missed": false}
                }),
            )
        };
        let payload = MAX_LINE - reply("").to_line().len();
        let exact = format!("{}{}", "é\n".repeat(payload / 4), "x".repeat(payload % 4));
        for (text, missed) in [(exact.clone(), false), (exact + "x", true)] {
            let expected = if missed {
                json!({"status": status, "page": {"events": [], "missed": true}})
            } else {
                reply(&text).item.unwrap()
            };
            let page = EventPage {
                missed: false,
                events: vec![
                    (
                        10,
                        SessionEvent::Message {
                            role: "assistant".into(),
                            text: text.into(),
                            truncated: false,
                            draft_id: None,
                        },
                    ),
                    (11, SessionEvent::Quiet),
                ],
            };
            let Sent { line, consumed, .. } = page_line(id, &status, page, None, None).unwrap();
            assert_eq!(consumed, Some(10));
            assert!(line.ends_with('\n'));
            if !missed {
                assert_eq!(line.len(), MAX_LINE);
            }
            let decoded: Response = serde_json::from_str(&line).unwrap();
            assert_eq!(decoded.id, id);
            assert_eq!(decoded.item, Some(expected));
        }
    }

    #[test]
    fn draft_rides_only_a_page_that_reaches_the_latest_event() {
        let status = StatusView {
            phase: Phase::Live,
            session: None,
            notice: None,
        };
        let draft = Draft {
            id: 7,
            text: "\"한글\" 🌱\n".into(),
        };
        let message = |n| {
            (
                n,
                SessionEvent::Message {
                    role: "assistant".into(),
                    text: "done".into(),
                    truncated: false,
                    draft_id: Some(6),
                },
            )
        };
        let page = |events| EventPage {
            missed: false,
            events,
        };
        let item = |sent: &Sent| {
            serde_json::from_str::<Response>(&sent.line)
                .unwrap()
                .item
                .unwrap()
        };
        // Caught up: the draft follows the settled message on the same line.
        let sent = page_line(
            1,
            &status,
            page(vec![message(5)]),
            Some((4, 5)),
            Some(&draft),
        )
        .unwrap();
        assert!(sent.current);
        assert_eq!(
            item(&sent),
            json!({"status": status, "page": {"events": [[5, {"kind": "message", "role": "assistant",
                "text": "done", "truncated": false, "draft_id": 6}]], "missed": false},
                "draft": {"id": 7, "text": "\"한글\" 🌱\n"}})
        );
        // Still catching up: no draft field at all, so the client keeps what it shows.
        let sent = page_line(
            1,
            &status,
            page(vec![message(5)]),
            Some((4, 9)),
            Some(&draft),
        )
        .unwrap();
        assert!(!sent.current);
        assert_eq!(item(&sent).get("draft"), None);
        // An empty current page carries the draft alone; without one, no field.
        let sent = page_line(1, &status, page(vec![]), Some((9, 9)), Some(&draft)).unwrap();
        assert!(sent.current && item(&sent)["draft"]["id"] == 7);
        let sent = page_line(1, &status, page(vec![]), Some((9, 9)), None).unwrap();
        assert!(sent.current && item(&sent).get("draft").is_none());
    }

    #[test]
    fn a_row_that_exactly_fits_is_sent_before_the_draft_which_waits_for_an_empty_page() {
        let status = StatusView {
            phase: Phase::Live,
            session: None,
            notice: None,
        };
        let row = |text: String| {
            (
                10,
                SessionEvent::Message {
                    role: "assistant".into(),
                    text: text.into(),
                    truncated: false,
                    draft_id: None,
                },
            )
        };
        let empty = page_line(
            1,
            &status,
            EventPage {
                missed: false,
                events: vec![row(String::new())],
            },
            None,
            None,
        )
        .unwrap();
        let text = "x".repeat(MAX_LINE - empty.line.len());
        let draft = Draft {
            id: 3,
            text: "preview".into(),
        };
        let full = EventPage {
            missed: false,
            events: vec![row(text.clone())],
        };
        let sent = page_line(1, &status, full, Some((9, 10)), Some(&draft)).unwrap();
        assert_eq!(sent.line.len(), MAX_LINE);
        assert_eq!(sent.consumed, Some(10));
        assert!(!sent.current && sent.draft_pending);
        let item = serde_json::from_str::<Response>(&sent.line)
            .unwrap()
            .item
            .unwrap();
        assert_eq!(item["page"]["missed"], false);
        assert_eq!(item["page"]["events"][0][1]["text"], text.as_str());
        assert_eq!(item.get("draft"), None);
        // Caught up, the next empty page carries it.
        let next = page_line(
            1,
            &status,
            EventPage::default(),
            Some((10, 10)),
            Some(&draft),
        )
        .unwrap();
        assert!(next.current && !next.draft_pending);
        let item = serde_json::from_str::<Response>(&next.line)
            .unwrap()
            .item
            .unwrap();
        assert_eq!(item["draft"], json!({"id": 3, "text": "preview"}));
    }
}
