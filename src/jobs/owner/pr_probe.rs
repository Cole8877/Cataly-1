//! One `gh` call a tick that tells which followed pull requests changed since their last full
//! read. The follower's six REST reads of a pull request stay the only source of what is reported:
//! this probe only says when they would find nothing new, so that an unchanged pull request costs
//! no `gh` call of its own. It asks GitHub's GraphQL API for what the reads depend on (state, head,
//! update time, comment, review and thread counts, each review's state, each check and status of
//! the head) and keeps a digest of the answer with the cursor.
//!
//! The probe can only make a read happen, never hide a change it sees: it is read before the full
//! read, a pull request with more than a page of reviews, threads or checks is never called
//! unchanged, a failed probe means every pull request is read as before, and whatever the probe
//! says a pull request is read in full again after [`BACKSTOP_MS`].

use std::collections::HashMap;
use std::fmt::Write as _;

use serde_json::Value;

use super::pr::{Cursor, Gh};

/// An unchanged pull request is still read in full this often.
pub(super) const BACKSTOP_MS: i64 = 30 * 60_000;
/// After a failed probe the next one waits this long; meanwhile every pull request is read in full.
pub(super) const RETRY_MS: i64 = 60 * 60_000;
/// Pull requests asked about in one call.
const CHUNK: usize = 20;

const FIELDS: &str = "state merged headRefOid updatedAt totalCommentsCount comments{totalCount} \
    reviews(first:100){totalCount pageInfo{hasNextPage} nodes{fullDatabaseId state}} \
    reviewThreads(first:100){totalCount pageInfo{hasNextPage} nodes{comments{totalCount}}} \
    commits(last:1){nodes{commit{oid statusCheckRollup{contexts(first:100){totalCount \
    pageInfo{hasNextPage} nodes{__typename ... on CheckRun{databaseId status conclusion} \
    ... on StatusContext{context state}}}}}}}";
/// Where an answer says whether a list has more than the page asked for.
const MORE_REVIEWS: &str = "/reviews/pageInfo/hasNextPage";
const MORE_THREADS: &str = "/reviewThreads/pageInfo/hasNextPage";
const CHECKS: &str = "/commits/nodes/0/commit/statusCheckRollup";
const MORE_CHECKS: &str = "/commits/nodes/0/commit/statusCheckRollup/contexts/pageInfo/hasNextPage";

/// `owner`, `name` and number of `owner/name#N`, when each is safe to write into a query.
fn parts(pr: &str) -> Option<(&str, &str, u64)> {
    let (repo, number) = pr.split_once('#')?;
    let (owner, name) = repo.split_once('/')?;
    let plain = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (plain(owner) && plain(name)).then_some((owner, name, number.parse().ok()?))
}

/// The query for `prs`, one alias (`p0`, `p1`, ...) each, in order.
fn query(prs: &[(&str, &str, u64)]) -> String {
    let mut text = String::from("query{");
    for (i, (owner, name, number)) in prs.iter().enumerate() {
        let _ = write!(
            text,
            "p{i}:repository(owner:\"{owner}\",name:\"{name}\"){{pullRequest(number:{number}){{...F}}}}"
        );
    }
    let _ = write!(text, "}} fragment F on PullRequest{{{FIELDS}}}");
    text
}

/// The digest of what the probe saw of one pull request; `None` when GitHub answered nothing for
/// it or one of its lists has more than a page.
fn print(pull: &Value) -> Option<String> {
    let whole = |at: &str| pull.pointer(at) == Some(&Value::Bool(false));
    // A head without any check has a null roll-up, and so no page to run over.
    let no_checks = pull.pointer(CHECKS) == Some(&Value::Null);
    (whole(MORE_REVIEWS) && whole(MORE_THREADS) && (whole(MORE_CHECKS) || no_checks))
        .then(|| crate::config::sha256_hex(pull.to_string().as_bytes()))
}

/// What each of `prs` looks like now, by its key; a pull request missing here must be read in
/// full.
pub(super) async fn read(
    gh: &Gh<'_, '_>,
    prs: &[String],
) -> Result<HashMap<String, String>, String> {
    let asked: Vec<(&String, (&str, &str, u64))> = prs
        .iter()
        .filter_map(|pr| parts(pr).map(|p| (pr, p)))
        .collect();
    let mut prints = HashMap::with_capacity(asked.len());
    for chunk in asked.chunks(CHUNK) {
        let refs: Vec<(&str, &str, u64)> = chunk.iter().map(|(_, p)| *p).collect();
        let field = format!("query={}", query(&refs));
        // The endpoint goes last, as in every other `gh api` call.
        let answer = gh.json(&["api", "-f", &field, "graphql"]).await?;
        for (i, (pr, _)) in chunk.iter().enumerate() {
            let found = answer
                .pointer(&format!("/data/p{i}/pullRequest"))
                .and_then(print);
            if let Some(found) = found {
                prints.insert((*pr).clone(), found);
            }
        }
    }
    Ok(prints)
}

/// Whether the full read of a pull request can be left out this tick: it was read in full within
/// [`BACKSTOP_MS`], and the probe sees what it saw then.
pub(super) fn unchanged(cursor: &Cursor, print: Option<&String>, now: i64) -> bool {
    cursor.state == "open"
        && !cursor.print.is_empty()
        && print == Some(&cursor.print)
        && (0..BACKSTOP_MS).contains(&(now - cursor.read_ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pull(reviews_more: bool, checks: &Value) -> Value {
        json!({
            "state": "OPEN", "merged": false, "headRefOid": "abc", "updatedAt": "t",
            "totalCommentsCount": 1, "comments": {"totalCount": 1},
            "reviews": {"totalCount": 0, "pageInfo": {"hasNextPage": reviews_more}, "nodes": []},
            "reviewThreads": {"totalCount": 0, "pageInfo": {"hasNextPage": false}, "nodes": []},
            "commits": {"nodes": [{"commit": {"oid": "abc", "statusCheckRollup": checks}}]}
        })
    }

    fn checks(conclusion: &str, more: bool) -> Value {
        json!({"contexts": {"totalCount": 1, "pageInfo": {"hasNextPage": more},
            "nodes": [{"__typename": "CheckRun", "databaseId": 7, "status": "COMPLETED",
                "conclusion": conclusion}]}})
    }

    #[test]
    fn a_print_follows_what_the_reads_depend_on_and_needs_whole_lists() {
        let quiet = print(&pull(false, &checks("SUCCESS", false))).unwrap();
        assert_eq!(
            print(&pull(false, &checks("SUCCESS", false))).unwrap(),
            quiet
        );
        assert_ne!(
            print(&pull(false, &checks("FAILURE", false))).unwrap(),
            quiet
        );
        // A pull request without checks has a print too, and another one.
        assert_ne!(print(&pull(false, &Value::Null)).unwrap(), quiet);
        // More than a page of reviews or checks, or no answer: never called unchanged.
        assert_eq!(print(&pull(true, &checks("SUCCESS", false))), None);
        assert_eq!(print(&pull(false, &checks("SUCCESS", true))), None);
        assert_eq!(print(&pull(true, &Value::Null)), None);
        assert_eq!(print(&Value::Null), None);
    }

    #[test]
    fn only_an_open_pull_request_read_lately_with_the_same_print_is_unchanged() {
        let cursor = Cursor {
            state: "open".into(),
            print: "p".into(),
            read_ms: 1_000,
            ..Cursor::default()
        };
        let same = "p".to_string();
        assert!(unchanged(&cursor, Some(&same), 1_000 + BACKSTOP_MS - 1));
        assert!(
            !unchanged(&cursor, Some(&same), 1_000 + BACKSTOP_MS),
            "the backstop read"
        );
        assert!(
            !unchanged(&cursor, Some(&same), 999),
            "a clock that went back"
        );
        assert!(
            !unchanged(&cursor, Some(&"q".to_string()), 2_000),
            "it changed"
        );
        assert!(!unchanged(&cursor, None, 2_000), "the probe said nothing");
        let never_probed = Cursor {
            print: String::new(),
            ..cursor.clone()
        };
        assert!(!unchanged(&never_probed, Some(&String::new()), 2_000));
        let closed = Cursor {
            state: "closed".into(),
            ..cursor
        };
        assert!(!unchanged(&closed, Some(&same), 2_000));
    }

    #[test]
    fn the_query_names_each_pull_request_and_refuses_odd_keys() {
        assert_eq!(parts("me/tool#12"), Some(("me", "tool", 12)));
        for odd in ["me/to\"ol#1", "me/tool", "me#1", "me/tool#x", "a b/c#1"] {
            assert_eq!(parts(odd), None, "{odd}");
        }
        let q = query(&[("me", "tool", 12), ("o", "r.x", 3)]);
        assert!(
            q.contains(r#"p0:repository(owner:"me",name:"tool"){pullRequest(number:12){...F}}"#)
        );
        assert!(q.contains(r#"p1:repository(owner:"o",name:"r.x"){pullRequest(number:3){...F}}"#));
    }
}
