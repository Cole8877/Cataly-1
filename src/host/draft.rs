//! The assistant message being written, as a transient preview. A draft is never a numbered
//! event: the runtime keeps at most one under its state lock, replaces it as text arrives and
//! clears it when the message ends, the turn ends, or the session stops or faults. The final
//! `message` event names the draft it settles with `draft_id`.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;

use super::dialogs::{clean, last_units};

/// The visible text so far of one assistant message, bounded like its final `message` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Draft {
    /// Unique per assistant message within the session.
    pub(crate) id: u64,
    pub(crate) text: Arc<str>,
}

/// A session's active draft, the ID counter, and the wakeup for followers.
pub(crate) struct Drafts {
    next: u64,
    active: Option<Draft>,
    changed: watch::Sender<()>,
}

impl Default for Drafts {
    fn default() -> Self {
        Self {
            next: 0,
            active: None,
            changed: watch::channel(()).0,
        }
    }
}

/// Text is shown as the final message would keep it: control characters removed and the last
/// `limit` UTF-16 units.
fn visible(raw: &str, limit: usize) -> Arc<str> {
    let cleaned = if raw
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        clean(raw)
    } else {
        raw.to_owned()
    };
    last_units(&cleaned, limit).into()
}

impl Drafts {
    pub(crate) fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub(crate) fn active(&self) -> Option<Draft> {
        self.active.clone()
    }

    /// Shows `raw` as the active draft, starting a new one if none is active. Blank text shows
    /// nothing yet.
    pub(crate) fn show(&mut self, raw: &str, limit: usize) {
        let text = visible(raw, limit);
        if text.trim().is_empty() {
            return;
        }
        match &mut self.active {
            Some(draft) if *draft.text == *text => return,
            Some(draft) => draft.text = text,
            None => {
                self.next += 1;
                self.active = Some(Draft {
                    id: self.next,
                    text,
                });
            }
        }
        self.changed.send_replace(());
    }

    /// Ends the active draft, returning its ID for the message that settles it.
    pub(crate) fn settle(&mut self) -> Option<u64> {
        let draft = self.active.take()?;
        self.changed.send_replace(());
        Some(draft.id)
    }

    /// Drops the active draft without a message (the turn ended, the session stopped or faulted).
    pub(crate) fn clear(&mut self) {
        self.settle();
    }
}

/// Text bytes the assembled message keeps from its end: more than any final cut needs (1536
/// UTF-16 units, at most 4 bytes each, before control characters are removed). The assembly is
/// trimmed back to this once it holds twice as much, so its memory and per-frame work stay bounded
/// however long the message runs or however many blocks it has.
const KEEP: usize = 8 * 1024;
/// Text blocks remembered; earlier ones only matter once later ones are short.
const MAX_BLOCKS: usize = 64;

/// An rpc-ui assistant message assembled from `message_update` frames. OMP sends each update
/// either as the full partial message (`messageUpdates: "full"`, the default) or, after
/// `set_event_filter` with `messageUpdates: "delta"`, as the touched block only. Only text blocks
/// are kept; thinking, tool calls and errors never reach the draft. The final `message_end`
/// replaces whatever this showed.
#[derive(Default)]
pub(crate) struct Building {
    message: Option<String>,
    blocks: BTreeMap<u64, String>,
}

/// The last `limit` bytes of `text`, starting at a character.
fn tail(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut at = text.len() - limit;
    while !text.is_char_boundary(at) {
        at += 1;
    }
    &text[at..]
}

/// The text blocks of a full content array, copying only the bytes [`KEEP`] holds.
fn text_blocks(content: Option<&Value>) -> BTreeMap<u64, String> {
    let mut blocks = BTreeMap::new();
    let Some(content) = content.and_then(Value::as_array) else {
        return blocks;
    };
    let mut left = KEEP;
    for (n, block) in content.iter().enumerate().rev() {
        let n = n as u64;
        if left == 0 || blocks.len() == MAX_BLOCKS {
            break;
        }
        if block.get("type").and_then(Value::as_str) == Some("text")
            && let Some(text) = block.get("text").and_then(Value::as_str)
        {
            let kept = tail(text, left);
            left -= kept.len();
            blocks.insert(n, kept.to_owned());
        }
    }
    blocks
}

impl Building {
    pub(crate) fn reset(&mut self) {
        self.message = None;
        self.blocks.clear();
    }

    /// Drops the earliest blocks and bytes once the assembly outgrows its bound.
    fn trim(&mut self) {
        while self.blocks.len() > MAX_BLOCKS {
            self.blocks.pop_first();
        }
        if self.blocks.values().map(String::len).sum::<usize>() <= 2 * KEEP {
            return;
        }
        let mut left = KEEP;
        let mut first = None;
        for (n, block) in self.blocks.iter_mut().rev() {
            if left == 0 {
                break;
            }
            if block.len() > left {
                let drop = block.len() - tail(block, left).len();
                block.drain(..drop);
                block.shrink_to(KEEP);
            }
            left -= block.len();
            first = Some(*n);
        }
        if let Some(first) = first {
            self.blocks = self.blocks.split_off(&first);
        }
    }

    /// Applies one `message_update` frame; returns the message's text so far when the frame
    /// belongs to an assistant message and carried text.
    pub(crate) fn update(&mut self, frame: &Value) -> Option<String> {
        let message = frame.get("message")?;
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            return None;
        }
        let id = frame
            .get("messageId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if id != self.message {
            self.reset();
            self.message = id;
        }
        if let Some(content) = message.get("content") {
            // A full snapshot replaces whatever was assembled.
            self.blocks = match content {
                Value::String(text) => BTreeMap::from([(0, tail(text, KEEP).to_owned())]),
                _ => text_blocks(Some(content)),
            };
        } else {
            let event = frame.get("assistantMessageEvent")?;
            let index = event.get("contentIndex").and_then(Value::as_u64);
            match (event.get("type").and_then(Value::as_str)?, index) {
                ("start", _) => {
                    self.blocks = text_blocks(event.pointer("/message/content"));
                }
                ("text_start", Some(n)) => {
                    self.blocks.insert(n, String::new());
                }
                ("text_delta", Some(n)) => {
                    let delta = event.get("delta").and_then(Value::as_str)?;
                    let block = self.blocks.entry(n).or_default();
                    if delta.len() >= KEEP {
                        block.clear();
                        block.shrink_to(KEEP);
                        block.push_str(tail(delta, KEEP));
                    } else {
                        block.push_str(delta);
                    }
                }
                ("text_end", Some(n)) => {
                    let content = event.get("content").and_then(Value::as_str)?;
                    self.blocks.insert(n, tail(content, KEEP).to_owned());
                }
                _ => return None,
            }
            self.trim();
        }
        // Joined as the final message joins its text blocks.
        Some(self.blocks.values().map(String::as_str).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn delta(id: &str, event: Value) -> Value {
        let mut frame =
            json!({"type": "message_update", "messageId": id, "message": {"role": "assistant"}});
        frame["assistantMessageEvent"] = event;
        frame
    }

    #[test]
    fn delta_frames_keep_text_blocks_only_in_index_order() {
        let mut b = Building::default();
        assert_eq!(
            b.update(&delta(
                "msg-1",
                json!({"type": "start", "message": {"role": "assistant", "content": []}})
            )),
            Some(String::new())
        );
        b.update(&delta("msg-1", json!({"type": "thinking_start", "contentIndex": 0, "block": {"type": "thinking", "thinking": ""}})));
        assert_eq!(
            b.update(&delta(
                "msg-1",
                json!({"type": "thinking_delta", "contentIndex": 0, "delta": "secret"})
            )),
            None
        );
        b.update(&delta(
            "msg-1",
            json!({"type": "text_start", "contentIndex": 1, "block": {"type": "text"}}),
        ));
        b.update(&delta(
            "msg-1",
            json!({"type": "text_delta", "contentIndex": 1, "delta": "한글 "}),
        ));
        assert_eq!(
            b.update(&delta(
                "msg-1",
                json!({"type": "text_delta", "contentIndex": 1, "delta": "🌱"})
            )),
            Some("한글 🌱".into())
        );
        b.update(&delta(
            "msg-1",
            json!({"type": "toolcall_delta", "contentIndex": 2, "delta": "{\"cmd\""}),
        ));
        assert_eq!(
            b.update(&delta(
                "msg-1",
                json!({"type": "text_end", "contentIndex": 1, "content": "한글 🌱!"})
            )),
            Some("한글 🌱!".into())
        );
        assert_eq!(
            b.update(&delta(
                "msg-1",
                json!({"type": "error", "reason": "error", "error": {"errorMessage": "boom"}})
            )),
            None
        );
        // A new message ID starts over.
        assert_eq!(
            b.update(&delta(
                "msg-2",
                json!({"type": "text_delta", "contentIndex": 0, "delta": "next"})
            )),
            Some("next".into())
        );
    }

    #[test]
    fn full_snapshots_replace_and_other_roles_are_ignored() {
        let mut b = Building::default();
        let full = |content: Value| {
            json!({"type": "message_update", "messageId": "msg-1",
                "message": {"role": "assistant", "content": content},
                "assistantMessageEvent": {"type": "text_delta", "contentIndex": 1, "delta": "b"}})
        };
        let text = b.update(&full(json!([
            {"type": "thinking", "thinking": "private"},
            {"type": "text", "text": "ab"},
            {"type": "toolCall", "id": "t", "name": "bash", "arguments": {"cmd": "x"}},
        ])));
        assert_eq!(text, Some("ab".into()));
        let user = json!({"type": "message_update", "message": {"role": "user", "content": "hi"}});
        assert_eq!(b.update(&user), None);
    }

    #[test]
    fn assembly_stays_bounded_across_long_text_and_many_blocks() {
        let mut b = Building::default();
        // Long Unicode deltas: the tail stays exact and the kept bytes bounded.
        let chunk = "é🌱".repeat(100);
        let mut whole = String::new();
        for _ in 0..200 {
            whole.push_str(&chunk);
            let text = b
                .update(&delta(
                    "m",
                    json!({"type": "text_delta", "contentIndex": 0, "delta": chunk}),
                ))
                .unwrap();
            assert!(text.len() <= 2 * KEEP + chunk.len());
            assert!(whole.ends_with(&text) && text.len() + 4 > KEEP.min(whole.len()));
        }
        assert!(b.blocks[&0].capacity() <= 4 * KEEP);
        // One huge delta is cut before it is copied.
        let huge = "가".repeat(KEEP);
        let text = b
            .update(&delta(
                "m",
                json!({"type": "text_delta", "contentIndex": 0, "delta": huge}),
            ))
            .unwrap();
        assert!(huge.ends_with(&text) && text.len() <= KEEP);
        // Thousands of interleaved blocks: only the latest few are remembered, in order.
        let mut b = Building::default();
        for n in 0..5_000u64 {
            b.update(&delta(
                "m",
                json!({"type": "text_start", "contentIndex": 2 * n, "block": {"type": "text"}}),
            ));
            b.update(&delta(
                "m",
                json!({"type": "text_delta", "contentIndex": 2 * n, "delta": format!("{n},")}),
            ));
            b.update(&delta(
                "m",
                json!({"type": "toolcall_delta", "contentIndex": 2 * n + 1, "delta": "x"}),
            ));
        }
        assert!(b.blocks.len() <= MAX_BLOCKS);
        let text = b
            .update(&delta(
                "m",
                json!({"type": "text_delta", "contentIndex": 9_998, "delta": "end"}),
            ))
            .unwrap();
        assert!(text.ends_with("4998,4999,end"), "{text}");
        // A full snapshot copies only the tail it keeps.
        let content: Vec<Value> = (0..5_000)
            .map(|n| json!({"type": "text", "text": format!("{n}🌱")}))
            .collect();
        let full =
            json!({"type": "message_update", "message": {"role": "assistant", "content": content}});
        let text = b.update(&full).unwrap();
        assert!(b.blocks.len() <= MAX_BLOCKS && text.ends_with("4998🌱4999🌱"));
    }

    #[test]
    fn drafts_number_per_message_and_bound_like_the_final_cut() {
        let mut d = Drafts::default();
        let mut rx = d.subscribe();
        d.show("  \n", 8);
        assert_eq!(d.active(), None);
        assert!(!rx.has_changed().unwrap());
        d.show("hello\u{1b}[0m world", 8);
        assert_eq!(
            d.active().unwrap(),
            Draft {
                id: 1,
                text: "0m world".into()
            }
        );
        assert!(rx.has_changed().unwrap());
        rx.borrow_and_update();
        d.show("hello\u{1b}[0m world", 8);
        assert!(!rx.has_changed().unwrap(), "unchanged text wakes nobody");
        assert_eq!(d.settle(), Some(1));
        assert_eq!(d.settle(), None);
        d.show("next", 8);
        assert_eq!(d.active().unwrap().id, 2);
        d.clear();
        assert_eq!(d.active(), None);
    }
}
