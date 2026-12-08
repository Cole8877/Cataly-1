//! The hub's store maintenance task (DESIGN 7.2): the first pass ten minutes after start prunes the
//! store and removes the files of what it pruned.

use std::time::Duration;

use tokio::sync::watch;

use super::{MAINTENANCE_FIRST, maintenance};
use crate::store::tests::{event, open_temp};

#[tokio::test(start_paused = true)]
async fn the_first_pass_prunes_the_store_and_removes_the_pruned_files() {
    let (store, _writer, dir) = open_temp("hub-maintenance");
    let (old, recent) = (dir.join("old.txt"), dir.join("recent.txt"));
    std::fs::write(&old, "old").unwrap();
    std::fs::write(&recent, "recent").unwrap();
    // Two events more than the backlog keeps: the oldest two go, the first with its file.
    let mut events: Vec<_> = (0..1002)
        .map(|_| event("hub", "stream.line", &[]))
        .collect();
    events[0].body_path = Some(old.display().to_string());
    events[1001].body_path = Some(recent.display().to_string());
    store.append_events(events).await.unwrap();
    let kept = || async { store.read(|r| r.events_after(0, 2000)).await.unwrap().len() };

    let (stop, stopped) = watch::channel(false);
    let task = tokio::spawn(maintenance(store.clone(), stopped));
    tokio::time::sleep(MAINTENANCE_FIRST.saturating_sub(Duration::from_secs(1))).await;
    assert_eq!(kept().await, 1002, "nothing before the first pass is due");
    assert!(old.exists());

    tokio::time::sleep(Duration::from_secs(2)).await;
    // The stop is read only between passes, so the task ends after the pass under way.
    stop.send(true).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(kept().await, 1000);
    assert!(!old.exists(), "the pruned event's file is removed");
    assert!(recent.exists(), "a kept event's file stays");
}
