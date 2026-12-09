# Evidence and reporting: behaviour spec

Behaviour spec written for Cataly 0.2.0 and edited up to 0.2.10; for what changed in 0.2.11, see `CHANGELOG.md`. Origin: `docs/provenance.md`.

## Purpose

Lanes do the work; the lead and the owner need to know what happened without reading transcripts. This area covers
how a lane tells the daemon what it did and what that claim rests on, how the daemon decides whether a claim shows
real change, how a report reaches the lead and the messenger thread, the few durable records the lead keeps so that
a restart or a context compaction loses nothing (owner requests, questions put to the owner, learned rules, a lane's
completed steps, published files), the read-only status view and its chat copy, the checker that decides whether a
completion condition holds, and the delivery of a message from the lead to a lane.

Users: lane main sessions (report, attach evidence, record steps), the lead session (reads, relays, keeps the
records, messages lanes), the owner (answers questions, reads the status message), and the daemon (single writer of
every record below, enforcer of every rule). The supervision area consumes the last-progress mark defined here; the
lane lifecycle area consumes the completion checker, the step records and the published-file list.

## Capabilities

| ID | Capability | Used by | Verdict | Reason |
| --- | --- | --- | --- | --- |
| EVR-01 | Lane report with a kind and text, stored durably | lanes, lead | KEEP | The single channel from a lane back to the lead; small and testable. |
| EVR-02 | Lane progress state derived from the latest report | status, supervision | MERGE into EVR-01 | A pure function of the report record. |
| EVR-03 | Activity and stall guesses from terminal screen text | supervision | DROP | Screen scraping; OMP agent events give the same facts exactly. |
| EVR-04 | Fixed labelled layout for a lane's final report | lanes | MERGE into LANE-02 | Prompt guidance only; the daemon never parses it. |
| EVR-05 | Short owner-facing summary beside the detailed text | thread relay | SIMPLIFY | One optional field; no separate posting mode switch per lane. |
| EVR-06 | File evidence (content hash of a named file) | lanes | SIMPLIFY | Keep hash plus stability check; drop the timestamp-race machinery. |
| EVR-07 | Tool-call evidence (fingerprint of a completed tool result) | lanes | SIMPLIFY | The extension sees results directly; keep a short refusal list. |
| EVR-08 | Evidence novelty and the last-progress mark | supervision | KEEP | The only honest progress measure; cheap to compute. |
| EVR-09 | Ordering numbers shared across two journals | last-progress mark | MERGE into EVR-08 | A single writer orders acceptances by itself. |
| EVR-10 | Passive scan of changed files (git status plus stat marks, 256 a cycle) | supervision | DROP | Polling the disk; tool events from OMP show writes as they happen. |
| EVR-11 | Binding a report to the lane run and session that wrote it | daemon | SIMPLIFY | The extension connection already identifies the run; no environment variables. |
| EVR-12 | Report receipt with a stable ID | lanes, lead | KEEP | Needed for dedupe, relay linking and completion claims. |
| EVR-13 | Lane pastes its own report line into the lead's input | lanes | DROP | Duplicates a daemon duty, needs terminal checks, and can be lost or doubled. |
| EVR-14 | Report relay to the lane's messenger thread | owner | SIMPLIFY | Daemon posts directly; drop the shell hook and two-pass screen hold. |
| EVR-15 | Lead acknowledges a manual relay and links a reply receipt | lead | MERGE into EVR-14 | Automatic when the lead replies through the daemon. |
| EVR-16 | A stuck report names what it waits for (CI, label, session) | supervision | DROP | Dropped with COORD-42 in 0.2.9; the report text names the wait. |
| EVR-17 | Published files: configured roots, filters, versions, public link | owner | DROP | Removed in 0.2.9 (owner, 2026-11-28): unused; the lead shares files as the owner asks. Registrations made earlier stay. |
| EVR-18 | Operator-reported delivery receipts and step cross-links for files | lead | DROP | Self-asserted data that proves nothing. |
| EVR-19 | Keep a worktree that holds a published file at close | close | MERGE into LANE-24 | One more condition in the worktree removal rule; still guards files published before 0.2.9. |
| EVR-20 | Step records with remote-effect receipts, idempotent by step | lanes | KEEP | Stops repeated pushes, merges and deploys after a crash or reopen. |
| EVR-21 | Track pull-request links found in step records and claims | PR follow-up | MERGE into the PR follow-up area | Same link extraction, owned there. |
| EVR-22 | Owner question ledger (ask, bind message, answer, withdraw, digest) | lead, owner | SIMPLIFY | Keep the record; single writer removes the readback protocol. |
| EVR-23 | Matching an owner reply to its open question | lead | SIMPLIFY | The daemon matches on intake instead of the lead running a lookup. |
| EVR-24 | Lead chooses among named options of a lead-decidable question | lead | KEEP | Saves the owner from trivia while keeping a written reason. |
| EVR-25 | Request log of owner requests (open, next step, notes, close) | lead | SIMPLIFY | Keep the record; the boot summary reads it. |
| EVR-26 | Generated Markdown copy of the request log | operator | DROP | A second file to guard; the summary and listing cover it. |
| EVR-27 | Learned rules handed to new lanes (repo and global) | lead, lanes | DROP | Removed in 0.2.9 (owner, 2026-11-28): OMP memory carries lessons; stored rules stay, unread. |
| EVR-28 | Recovery summary after restart or compaction | lead | SIMPLIFY | Pushed by the extension on the right event; no command to remember. |
| EVR-29 | Read-only status view | lead, voice, owner | KEEP | One call answers "what is going on". |
| EVR-30 | Status message kept current in a chat | owner | DROP | Lane board removed in 0.2.9; the ops panel keeps the publication and uncertain-create recovery mechanism. |
| EVR-31 | Duration estimate from past lanes with a key prefix | lead | DROP | Rarely right, never acted on. |
| EVR-32 | Completion-signal checker | lifecycle, queue | SIMPLIFY | Structured input; drop the package-registry kind (a command covers it). |
| EVR-33 | Lead-to-lane message delivery with an in-doubt fence | lead | SIMPLIFY | rpc answers remove most doubt; serialise in memory, not with lock files. |
| EVR-34 | Short notices to a lane about its claim or an objection | lifecycle | MERGE into EVR-33 | Same path with no waiting. |
| EVR-35 | Proof that an inbound item reached the lead's transcript | intake | MERGE into DISC-IN-15 | Already specified as the hand-off confirmation. |
| EVR-36 | Owner requests not yet answered, and the reminder before the lead stops | lead | MERGE into DISC-OUT-09 | Specified in the outbound area. |
| EVR-37 | Extra prompt block for one model family about batching bookkeeping | lanes | DROP | Model-specific prompt patch; one tool call replaces the shell chain. |
| EVR-38 | Compare lane records with live sessions and store found session IDs | lead | MERGE into LANE-27 | Same as the drift report. |
| EVR-39 | Pull-request policy check (commit identity, fixes need tests) | lanes | MERGE into EVR-32 | An optional signal kind; drop the UI test loop heuristic. Removed in 0.2.11: a command check covers repository-specific policy. |
| EVR-40 | Thread title "finished" mark and last-lane-in-thread election | lifecycle | MERGE into LANE-16 | Thread binding owns it. |
| EVR-41 | File locks with owner records, stale takeover, readback nonces, torn-line repair, stat caches | all records | DROP | One daemon writer and one embedded store make all of it unnecessary. |
| EVR-42 | Files posted as Discord attachments with a report or a lead answer | lanes, lead, owner | NEW | Mockups and screenshots belong in the thread or the answer. |

## Requirements

### Reports from a lane (EVR-01, EVR-02, EVR-05, EVR-11, EVR-12)

1. A lane reports through one tool that the Cataly OMP extension registers for the lane's main agent only.
   Subagents, the lead and unregistered sessions do not get it. The tool forwards the call to the daemon over the
   extension's connection and returns the daemon's answer.
2. Inputs: kind, one of progress, stuck, waiting-on-owner, stopped, finished; text, 1 to 8000 characters after
   trimming; optional owner summary, 1 to 500 characters; optional evidence lists (files, tool-call IDs; see 9-16).
   Empty text, an unknown kind or an oversize field is refused and nothing is stored.
3. Authority: the daemon accepts a report only when the calling connection belongs to the current run of an open
   lane and to the OMP session recorded for that run. A report from an earlier run, a closed lane, or a session the
   lane no longer owns is refused with "the lane moved on". The lane never names its own key; the daemon knows it.
4. The daemon assigns a per-lane increasing report number, the acceptance time from its own clock, and the run
   identity, writes the record durably, and only then answers. The answer carries the report ID (lane key plus
   number), the time, and one line on the attached items: "nothing attached", "all attached items were seen
   before", or "N of M attached items count as new".
5. If the write fails, the tool returns an error, nothing is relayed, and a retry is safe because nothing was stored.
6. The stored text is kept exactly. Any display of it (lead wake line, thread post, status) strips terminal escape
   sequences and control characters and folds line breaks into single spaces.
7. Lane progress state is derived from the newest report of the current run: progress gives moving; stuck and
   waiting-on-owner give waiting (waiting-on-owner lanes are never nudged); stopped gives stopped; finished gives
   finished. A lane with no report yet is moving. Reopening a lane starts a new run whose state starts as moving with
   no latest report.
8. Activity facts from OMP (agent turn started or ended, auto-compaction failed) may switch a moving lane to quiet
   and back, as the supervision area decides. They never replace waiting, stopped or finished.

### Evidence (EVR-06, EVR-07, EVR-08)

9. File evidence: each path is resolved against the lane session's working directory, then to its canonical path
   with symlinks resolved. It must be a regular file of at most 1 GiB. The daemon hashes its bytes with SHA-256 and
   compares device, inode, size and modification time before and after reading. A difference refuses the report
   with "file was being modified; retry after it settles". A missing path, a non-regular file, a symlink loop and an
   unreadable file are each refused with their own reason. A worker lane's working directory is on its worker:
   there the file is resolved, sized and read through the worker's `stat` and `read`, at most 8 MiB (larger files
   are refused), and a changed resolved path or size between the `stat` before and after the read refuses the report
   the same way. On a worker the path must stay within the worker's root without `..`, and a symlink loop or an
   unreadable directory reads as missing (the worker's `stat` does not tell the reason).
10. Tool evidence: each ID must name a tool call on the session's current branch whose result is present, not an
    error, and not pruned, and whose result belongs to the same tool. The extension, not the lane, reads the branch.
11. When a tool call only launched background work, it counts only if the extension saw OMP report that work as completed
    successfully; the extension then records the completed result's fingerprint for the call. A job still running,
    failed or cancelled is refused.
12. Refused because they organise the lane rather than change anything: the report tool; messaging and question
    tools; todo, goal and thinking tools; any call whose target is an agent or ask address; any shell or eval call
    that runs the product's own command line tool or whose output contains a report wake line. Also refused: any
    eval result in which a cell did not finish with success, and, for a launched run, any call the extension did not
    see start in this run.
13. Tool fingerprint: SHA-256 over the tool name, the visible result content (including images) and the structured
    result details, excluding run timing, job bookkeeping and output-file locations. A rerun with an identical
    result has the same fingerprint.
14. Evidence is all or nothing: one refused item refuses the whole report, naming the item and the reason.
15. Novelty: a file item is new when its hash differs from the last hash recorded for that canonical path in this
    run, or the path was never recorded. A tool item is new when its fingerprint was never recorded in this run.
    So a lane cannot earn progress by restating a report, saving a file with identical bytes, or repeating a call
    that yields an identical result.
16. The last-progress mark of a run is the acceptance time and identity of the latest new item, over reports and
    step records together, in daemon acceptance order. Supervision reads it; nothing else moves it.

### Getting a report to the lead and the thread (EVR-13, EVR-14, EVR-15)

17. On acceptance the daemon delivers one wake line to the lead: lane key, kind, report ID and the first 500
    characters of the display text, plus "(truncated)" when cut. Stuck, waiting-on-owner, stopped and finished start
    a lead turn; progress is queued for the lead's next turn without starting one.
18. The lane never sends anything into the lead's input itself.
19. Thread relay: when the lane has a messenger thread, the daemon posts the report there unless policy holds it.
    Policy, set in config: which kinds post automatically (default all) and whether raw text may be posted (default
    yes). If raw text may not be posted, only reports with an owner summary post automatically and the summary is used.
19a. A thread the lead takes (`[cataly] work_threads = "cataly"`, DISC-IN req. 41) is the lead's: the daemon posts
    neither the lane's reports nor the last words of a turn without a report there. Each wakes the lead instead,
    marked as not posted; the report is held ("held: Cataly's thread") and its files are not posted. The lead
    receives private paths and file references from that report and may select any for a normal answer (reqs. 67–68).
    A reference grants no permission to post and names the current local file, not a copy.
19b. A lane with no thread has nowhere to post the last words of a turn without a report: they reach the lead with
    its next wake, like a report that needs nobody, marked as not posted because the lane has no thread, and nothing
    is posted in the room the lane started from.
20. A thread post reads "Lane update:" followed by the summary or display text, with the home directory
    shown as "~", any other absolute local path replaced by "[path removed]", web links reduced to origin and path,
    and mentions disabled. Each report ID is posted at most once.
21. A held report is announced to the lead once with the reason (kind not auto-posted, no summary, no thread).
22. A post rejected by the platform is retried at most 3 times with growing delay (30 s, 2 min, 10 min); after that
    the lead is told once. A post whose outcome is uncertain is never retried; the lead is told once.
23. When the lead itself replies in the thread through the daemon and names a report ID, the daemon marks that
    report relayed, links the outbound reply receipt (outbound area), and stops any pending automatic post for it.
24. Each report shows one relay state: not posted, held (reason), posted, posted by the lead with receipt, failed.

### Published files (EVR-17)

25.–29. Removed in 0.2.9 (EVR-17 dropped). Files registered before 0.2.9 stay in the store; a worktree holding one
    is still kept at close (EVR-19).

### Step records (EVR-20)

30. A lane records a completed step with: a step name unique within the lane (1 to 200 characters), a result
    (1 to 1000), an evidence reference (a link or path, 1 to 1000), zero or more remote-effect receipts (push commit,
    merge link, deploy ID; each 1 to 500), and optional file and tool evidence under rules 9-14.
31. The same step name with the same result, evidence and receipts returns the original record, marked unchanged;
    evidence is not read again. The same name with different content is refused as a conflicting step. A receipt
    already recorded under another step is refused, naming that step.
32. A step record is durable before the answer. It carries the run identity; if the run cannot be established it is
    still stored, marked "run unverified", because losing a receipt is worse.
33. When a lane is reopened or resumed, its instruction block lists every recorded step of the lane (all runs),
    newest last, and the lane can list them again with a tool. The instructions tell the lane that effects already
    listed must not be done again, and that an effect whose record may be missing because of a crash must be
    confirmed by looking at the remote system before anything is retried.

### Owner questions (EVR-22, EVR-23, EVR-24)

34. The lead records a question it puts to the owner: text (one line, 1 to 1000), a source reference (where the need
    came from, 1 to 400), optional lane, thread, 0 to 9 options (each one line, 1 to 200; none asks for a free
    answer), a recommended option
    number, a request-log item, and the posted message reference. The daemon assigns an 8-hex-digit ID.
    It posts the question in the Discord channel the lead names, else in the Discord thread the
    question belongs to (`discord:<id>`), else in the home channel. A named channel that is not a
    Discord channel ID, or one whose post is definitely rejected, is refused: nothing is recorded.
    An uncertain POST remains recorded and is reported as in doubt; it must not prompt another post.
35. Who settles: owner-only (the default) or lead-may-choose. Lead-may-choose needs at least 2 options and a thread;
    when a lane with a thread is given, it must be that thread. Cost, access, outside commitments, irreversible work
    and changes of scope stay owner-only; the lead's instructions say so, the daemon cannot judge content.
36. One open question per posted message. Binding a message that another open question holds is refused.
37. When an owner message arrives that replies to a message bound to an open question (Slack: to the bound thread
    root), the daemon records it as the answer before handing the message to the lead, and the hand-off says which
    question it answered. A bare number within the options names that option; for a question with options a number
    outside them is not recorded and the lead is told; other text, and any reply to a question without options, is a
    free answer. Replies to unbound messages are ordinary messages.
    A reply to the lead's open question, or the reply recorded as its answer, goes to the lead even in a thread an
    open lane owns; a later reply to a settled question is an ordinary message.
38. The lead may also record an owner answer by hand, citing the owner's message reference.
39. The lead may choose for a lead-may-choose question only: an option number in range, a reason (1 to 1000), and the
    reference of the message in the question's own thread that announced the choice. A different thread is refused.
40. Withdraw takes a reason. The first answer, choice or withdrawal settles a question; later attempts are refused
    with the current state.
41. Settling a question linked to an open request-log item appends a note to that item. If its notes would exceed
    16 KiB, this automatic note is skipped; the question ledger keeps the full outcome. If adding the note fails
    otherwise, the answer stays recorded and the lead is warned.
42. The digest lists open questions, one line each: ID, age in whole hours, lane, who may settle, the question and
    the numbered options with the recommended one marked. When reminding the owner, the lead uses this list rather
    than recalling questions itself.
43. Recording or answering a question has no effect on OMP's tool approvals; those are handled only where OMP asks.

### Request log (EVR-25)

44. The lead adds an item for each owner request: title (one line, 1 to 200), source reference (1 to 400), optional
    thread. It then sets the next step (replaces, 1 to 1000), appends notes (1 to 1000), and closes the item with a
    result (1 to 1000). Notes, including newline separators, are capped at 16 KiB of UTF-8; an append exceeding
    that cap is refused without changing the saved notes. Changing a closed item is refused. Listing shows open
    or all items.

### Learned rules (EVR-27)

45.–47. Removed in 0.2.9 (EVR-27 dropped). Stored rules stay; nothing reads or writes them.

### Recovery summary (EVR-28)

48. At the start of a lead session and after every compaction of it (OMP extension events), the extension adds a
    recovery summary from the daemon to the lead's context. It holds: each open lane with status, latest report kind
    and time or "no report", held or suspended lanes with reasons; every open request-log item with its next step;
    every open owner question (ID, age, lane, thread, question); the count of open owner obligations; and each
    damaged record by name. It is at most 8 KiB; overflow ends with "and N more" per section. The start of a lead
    session is a new conversation, or the lead's first connection after a daemon start; a later connection of a
    resumed or woken conversation is not a start and adds no summary.
49. Producing the summary changes nothing. If the daemon cannot be reached, the summary is one line saying so.

### Status view and status message (EVR-29, EVR-30)

50. The status view lists open lanes (or one named lane, open or closed), sorted by thread then key, each with: key,
    lane status, elapsed minutes, agent idle or working, goal state, approval pending, progress state and its time,
    latest report (time, kind, one line), latest step record (time, step, result), open questions for the lane,
    last nudge, last thread post, relay state of the latest report, and warnings. Totals: open questions, scheduled
    watches. Any value that could not be read shows as unknown with a warning; nothing is guessed. It writes nothing.
51.–53. Lane board posting was removed in 0.2.9. The ops panel still records a pending create before sending,
    never repeats an uncertain creation, and accepts the found message ID with `lane.board-found`
    (`destination: panel:<channel id>`). Confirmed posts are edited, not recreated.

### Completion signals (EVR-32, EVR-39)

54. A completion condition is a non-empty list of signals given in structured form at launch. Kinds: pull request
    merged (repository and number); issue closed (repository and number); command succeeds (argument list, optional
    output pattern); file check (path, optional SHA-256, optional JSON field path and expected value); web check (URL,
    expected status default 200, optional body pattern); pull request passes policy (repository and number). Changed
    in 0.2.11: the policy kind is no longer accepted (req. 58).
55. Launch refuses a condition with no signals or with an invalid signal, naming each one.
56. A check runs all signals in parallel and returns per signal pass or fail and a detail of at most 120 characters.
    The condition holds only if every signal passes. A signal that cannot be evaluated fails with the reason.
57. Pass rules. Merged: GitHub says merged and gives a merge commit. Closed: GitHub state closed. Command: run without
    a shell in the lane's directory, 120 s limit, exit 0 and the pattern (if any) matches standard output. File: path
    relative to the lane directory or home-relative, exists, hash equal and JSON field equal when given. Web: one GET,
    30 s limit, status equal and pattern (if any) matches the body. Every GitHub call is bounded at 120 s.
58. Policy pass: every commit's author and committer email equals the repository's configured identity (case
    insensitive), except that a merge commit's committer may be GitHub's no-reply address; and if any fix-type commit
    changes source files, the pull request adds or changes a test file or its description gives an explicit no-test
    reason. All commit and file pages are read; their totals must match the pull request's commit and changed-file
    counts, or the check fails as incomplete. Pull requests with more than 250 commits are refused because GitHub
    lists at most 250 commits. The head, description and both counts are read before and after; any change fails
    with "moved while being checked". Both snapshots and every page share one 120 s read deadline: each call gets
    only the remaining time, and expiry fails with a deadline reason. More than 3000 files in a commit or the
    pull request fails.
    A repository without a configured identity fails.
    Removed in 0.2.11: `pr_policy` is neither run nor accepted at launch. An older lane or queued launch that holds it
    still loads; its check reports that it cannot be evaluated and never passes.

### Message from the lead to a lane (EVR-33, EVR-34)

59. The lead sends text to a lane by key. Refused, with nothing sent, when the lane is closed, a close is in
    progress, the lane is suspended or held, it has no confirmed session, its run changed since the lead last read
    it, or an earlier delivery to it is in doubt (the refusal names that delivery).
60. Deliveries, holds and closes for one lane are serialised in the daemon. A delivery either finishes before a hold
    takes effect or sees the hold and is refused. A caller waits at most 30 s for its turn, then is refused with the
    name of the operation in progress.
61. Before sending, the daemon records the delivery as in doubt. It then submits the text through OMP rpc (headless)
    or the extension connection (tern). Outcomes: confirmed when OMP accepts the prompt; failed when OMP refuses it or
    the session cannot take input (not ready, approval prompt open), recorded and reported with the session state;
    unconfirmed when the connection drops or no answer arrives within 10 s, which leaves it in doubt.
62. An in-doubt delivery blocks further deliveries to that lane until the lead inspects the session and releases it
    with a note. Release only lifts the block; it never resends and never decides what happened.
63. Notices from the lifecycle area (claim recorded, objection) use the same path without waiting; a refused or
    unconfirmed notice is reported to the lead once.

### Files posted as attachments (EVR-42)

64. A lane's report may name files to attach (`attach`, relative to its working directory or absolute). They go
    with the report's thread post, as Discord attachments on its last part (images show inline). A lane without a
    Discord thread, or one on a worker PC, is refused. A held report posts no files.
65. Each file is checked when named, all or nothing (one refused file refuses the report or the answer, nothing
    stored): at most 10 regular files, together at most 24 MiB; inside a directory the session may post from (a
    lane: its working directory and worktrees; the lead: its working directory and the working directories and
    worktrees of the open lanes on this machine) before and after resolving symlinks; no hidden, secret-, token-,
    credential- or private-named or dependency directory part below it; a kind on the allow list (images, PDF,
    web page, style, script, JSON, Markdown, text, CSV, audio, video, fonts); text kinds free of secret-shaped
    strings. The canonical paths are stored.
66. At post time each file is read and checked again; one that went away or fails a check now is left out and
    named under the text. A report with files that posts at once answers when stored and posts on its own task.
67. The lead's `answer` may name files (`attach`) only on Discord and only when the message it answers is the
    owner's own words (his word, DESIGN 9.1): the lead never posts files on its own.
68. The files go as the answer's last part, a line naming them, stored in the outbox with the text parts and
    posted like them: once, with an enforced deterministic nonce, where the answer goes. The same answer with the
    same files again posts nothing new; other files make it a follow-up.

## Third-party interfaces used

- OMP extension API: tool registration for the lane main agent; `tool_execution_start`, `tool_execution_update`
  and `tool_execution_end` with background job state; reading the session's current branch entries; adding custom
  entries; `before_agent_start`, `agent_start`, `agent_end`, `session_start`, `session_compact` and `session_stop`;
  and sending a message that either starts a turn or waits for the next one.
- OMP rpc-ui protocol: submit a prompt to a headless session and read its acceptance answer.
- GitHub through `gh api` (read only): pull request, its commits and files, single commit, issue state.
- Discord REST: create message (with files as `multipart/form-data`), edit message, with allowed mentions empty.
  Telegram Bot API: sendMessage, editMessageText with chat and topic IDs.
- Plain HTTP GET for web signals.

## State that must survive a restart

- Per lane and run: every report (number, time, kind, text, summary, evidence items with hashes, relay state and
  receipt link) and every step record (with receipts, evidence and run identity).
- Per run: the set of evidence identities already seen with their last hash, and the last-progress mark.
- Per lane: published files with all versions; the in-doubt delivery, if any.
- The owner question ledger, the request log and the learned rules, with full history.
- Per status-message destination: message ID, last body, and the create-pending or in-doubt mark.
- Pending thread posts with their retry count.
- Each report's attachments (in its evidence) and each lead answer's files (in its outbox part).

## Problems in the old approach, and better ideas

- A lane wrote its report through a command-line tool, then pasted the resulting line into the lead's terminal after
  checking the lead was idle. That needed the lead's address, idle checks and "never resend" rules, and could still
  be lost. The daemon now wakes the lead itself on acceptance.
- Activity and stalls were judged from screen text (spinner words, prompt characters, compaction error phrases).
  OMP's own agent and compaction events replace all of it.
- Report authorship was proven by replaying an execution journal and an environment variable that lanes were told
  never to touch. The daemon owns the connection of each run, so authorship is known.
- Every record had its own lock file with owner records, two-minute stale takeover, rename-aside release, random
  readback tokens and repair of half-written lines; one record even used an embedded database only as a mutex.
  One daemon process writing one store removes this whole layer.
- A passive watcher listed changed files with git and re-hashed up to 256 per cycle to tell work from silence.
  Tool events already tell the daemon when a lane writes.
- Reports were relayed to threads through a configurable shell hook, with a two-pass hold for screen-read lines.
  The daemon posts through the messenger area directly.
- Questions needed the lead to run a lookup before reading a reply as an answer; the daemon can bind at intake.
- The status message was refreshed by a separate long-running loop process on a timer; it is now updated on change.
- Learned rules had five outcome states, of which only two changed behaviour.
- A Markdown copy of the request log, a duration estimator and operator-asserted delivery receipts added files and
  commands nobody needed to act.
- A prompt block patched one model family's habit of splitting bookkeeping across turns; with reports as one tool
  call the problem does not arise.
- Completion conditions used a home-grown text mini-language parsed with hand-written JSON scanning; structured
  input removes the parser and its error cases.

## Questions for the owner

1. Published files: do you use the public-link feature at all? If not, it can be dropped and the worktree-keeping
   rule with it.
2. Should progress-kind reports wake the lead (start a turn), or only wait for its next turn as proposed?
3. The pull-request policy check (commit identity, fixes need tests): keep it as a completion signal, or drop it?
   Resolved in 0.2.11: dropped; a command check covers it.
4. Text caps are new (8000 characters per report, 500 per summary, 1 GiB per evidence file). Are they acceptable?
5. Request log versus OMP's own goals and todos: keep a separate request log for the lead, or rely on OMP's?

## Naming correspondence in 0.2.11

The lead is now **Cataly**; a lane is a **work session**. Use `cataly_work` to report from a work session and `needs: cataly` when Cataly needs to reply. The `work.status` op and `cataly status work` show current work-session status.

See the [0.2.11 naming guide](../docs/config.md#names-in-0211) for current names and compatibility.
