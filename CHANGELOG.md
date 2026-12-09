# Changelog

## Unreleased

### Changes

- `cataly status stats --json` shows where an answer's time goes, per relay (`discord_answer`,
  `telegram_answer`, `slack_answer`): one read of the waiting answers, one lookup of the room an
  answer goes to, one part's post, and an answer stored to its first part's post stored. Nothing
  else about answers changes.
- Smaller release binaries. The bundled SQLite is built without the parts Cataly's store never
  uses (full-text search, R-trees, SOUNDEX, the `dbstat` table, STAT4), and Cataly's own code is
  compiled for size (`opt-level = "z"`): on linux-x64 the binary with voice goes from 23,528,312
  to 21,827,096 bytes (-7.2 %). A wake costs the hub about 0.2 ms more (p50 2.8 to 3.0 ms; the
  target is 5 ms). The store's file format and every query are as before.
- With `[ops] banner` or `thumbnail` set, the panel no longer reads and hashes both files (up to
  8 MiB each) every 30 seconds: it reads a file again only when it changed on disk. A replaced
  image still reaches the posted panel at the next pass.
- Following pull requests (`github` and `pr` jobs) starts far fewer `gh` processes. Each tick asks
  GitHub once which open pull requests changed (state, head, comments, reviews, review threads,
  checks) and reads only those in full; before, every open one was read with six `gh api` calls on
  every tick (192 calls and 32 s of CPU an hour on a hub following one or two). What is reported,
  and when a change is first seen, is as before; an unchanged pull request is still read in full
  every 30 minutes, and every one on each tick while that one call fails.
- Discord answers start sooner. Before its first part, an answer read the owner's message again to
  see whether a thread had been started from it: one more round trip to Discord. That read is left
  out when the Gateway already proves there is no thread: the message arrived live, no thread
  event has named it, and the Gateway session has lost nothing since. On the owner's hub an
  answer's first part is posted 463 ms after the answer is ready, where it was 889 ms (p50). After
  a new Gateway session, for a message read from history or after a restart, and once any thread
  event named the message, the read is made as before; where an answer goes is unchanged. A thread
  started while the connection is dead without the hub knowing (at most until the next heartbeat,
  about 41 s) is not seen: that answer is the reply in the channel, as when the read fails.
- The hub reads OMP's session files without building the entries it does not use. Tool results
  and compactions, which can be megabytes, are passed over by their type alone; a session resumed
  or checked is read by the few fields that name its model; and a request waiting for its answer
  is read again from the places of the lines that spoke plus what the file gained, not from the
  request to the end each time. On the owner's 14.6 MB session file a reply read during a long
  turn takes 11 ms where it took 105 ms and grows the reading process by 3 MB where it grew it by
  11 to 15, and the read before Cataly wakes or a work session is reopened takes 26 ms where it
  took 240 ms (the reading functions run on that file; the hub itself was not timed with them).
  What is found is what reading every entry whole finds; a line in a shape OMP does not write is
  still read whole.
- `work.open` names every fault of its arguments in one refusal, joined with "; and " (for
  example `note must be one line of 1 to 300 characters; and no model: give one or set [work]
  model`), where it named the first only and Cataly found the next by calling again. A call with
  one fault is refused in the same words as before, and a refused call still opens nothing.
- A work session whose checks passed and that waits only for your confirmation says so: its status
  ends with `주인님 확인 대기` (`awaiting the owner's confirmation`), `lane status` gives what you
  confirm as `awaiting_owner`, and its line on the ops panel's work-session list comes first with
  ✅ 확인 (Confirm) in place of Stop. The button does what the proof card's 정리 (Finish) does, and
  only you can press it.
- A closed work session's thread or forum post is archived again, as before 0.2.11, so finished
  work leaves the active thread list; the post keeps its 끝남 tag and your own tags. A thread another
  open work session still uses is not archived, and your message in an archived one opens it again
  as Discord always does. When Cataly edits a message in an archived thread (the proof card turning
  끝남, a closed question), it opens the thread for that edit and archives it again; a proof card
  posted there after the close is followed by archiving it again. A thread with no work session is
  left to Discord's own archiving after inactivity. Rolled back to 0.2.12, Cataly archives nothing
  and leaves archived threads as they are.

### Fixes

- A submitted work session no longer fails Cataly's close on checks it already passed.
  `work.close` ran every check again and counted an owner check as failing, so a work session
  waiting for your confirmation could never be closed that way, and one whose checks passed
  could fail later, for example a check of an open pull request once you merged it. Now the
  recorded proof stands. While your confirmation is pending, the close says so and names the
  proof card's button, the ops panel's or your own message. A proof that passed closes with only
  unsent work checked again. A work session that never submitted runs its checks as before, and
  the owner's word still overrides failing checks. A pending owner item reads `owner confirmation: …`
  (`주인님 확인: …` on the card) instead of `owner owner confirmation: …`.

### Internal

- `docs/measurements.md` records the 0.2.12 baseline: the idle hub's own CPU and that of the
  programs it starts, store commits, real wake and answer latencies, the release binary by part
  and four build settings tried.
- New tests: the lane record 0.2.12 stored still reads, and one stored now reads in 0.2.12 after
  a rollback; the hub's first store maintenance pass prunes the store and removes the pruned
  files; a reload gives a running job its new command and period; a tick's `gh` calls are counted
  with its pull requests unchanged, with one changed and with the change probe failing.
- `DESIGN.md` 2.3 states the idle memory check CI runs (a limit per target), in place of a
  comparison with `main` that was never built.
- The event kind `config.cleaned`, which nothing has emitted since 0.2.10, is gone from the
  table of kinds; stored events of that kind still read.
- Discord: a live message that is not the owner's moves its room's position without the
  Gateway's read loop waiting for that commit.
- The size limits CI holds the release binaries to follow the figures `main` printed after the
  smaller build, for the three targets that still had the 0.2.12 limits.
- `docs/measurements.md` has the answer path on the owner's hub by stage, before and after the
  source message's read was left out, and what one call to Discord's API costs from there.
- `docs/measurements.md` has one hour of real use by stage: where the time of a message and of a
  work session went, what waking Cataly costs, and the session-file reads before and after.

## 0.2.12 (2026-12-08)

### Upgrade notes

- A fix-only release for 0.2.11: no setting, store schema or command changes, and a rollback to
  0.2.11 needs nothing. OMP 19.4.8 is still the newest tested release.

### Fixes

- The ops panel updates again with three or more open work sessions. Discord refused its "All
  sessions" button because the button's symbol `≡` is not an emoji, and with it the whole panel
  edit (`board edit failed`, Discord error 50035) from 0.2.11 on. The reload and list-page buttons
  had the same problem; all four now use emoji Discord accepts (#645).

## 0.2.11 (2026-12-08)

### Upgrade notes

- Managed hubs from `install.sh` now run from a fixed executable, `~/.local/share/cataly/runtime/cataly`
  by default. The next service refresh moves an earlier install to that path. macOS may ask for
  privacy permissions once after the move, and on every upgrade if the release does not carry the
  same Apple Developer ID signing identity.
- Your main conversation is Cataly; separate repository conversations are work sessions.
  Use `cataly chat ...`, `cataly work ...`, and `cataly status chat|work`, with `[cataly]` and
  `[work]` settings. Setup uses `--model` and `--cwd`; worker capacity uses `work`.
  Tools use `cataly`, `cataly_work` and `work.*`.
  The old command, operation, argument and setting names still work with warnings for one version.
  Older extensions keep their executable tool names until restarted with the new extension.
  The control protocol stays compatible when updating the CLI without restarting the hub.
  Rollback checks the previous binary's config parser before switching. When it needs old setting
  names, Cataly keeps a private copy of the original and changes only those spellings.
  Existing saved sessions, queued work, database fields and recovery paths are kept.
  New conversation and work-session events use `chat.*` and `work.*`; old event records stay readable.
- A work session now starts from your own message. Cataly names it in `work.open` (`origin`, or
  `thread_from`), and the session gets its text as Cataly received it, plus at most one line of
  Cataly's (`note`). Cataly no longer writes a request for it; `request` and `request_file` from
  Cataly still work with a warning for one version, and `cataly work open` still takes the request
  you type.
- Status is in the ops panel and `cataly status [area]`; choose `chat`, `work [key]`, a messenger,
  `voice`, `jobs`, `workers`, or `stats`. Work-session rows share the panel's renderer.
  `work.status` replaces `lane.list` and `lane.board`. Separate status/list commands are now
  `cataly status` areas; their 0.2.10 spellings (`lane list`, `discord status`, `job list`,
  `worker list`, `stats` and the others) still run for this version with one warning on stderr,
  as do `pr follow`/`unfollow`, `job enable`/`disable` and `voice restart`; ask Cataly instead.
  Recovery commands, including `chat status`, `chat accept-model`, and work interrupt/answer, remain.
- Events are stored once in SQLite. Use `cataly events --follow` and `cataly events --body <id>`;
  long event messages link to that exact body instead of a copied file. Existing event logs stay
  untouched. Home backups stop tracking `logs/` without deleting local files or old commits.
- `cataly limits` is replaced by `omp usage`; for this version it runs `omp usage` with a
  warning. Quota alerts and the panel's usage view remain. `[limits]` is accepted with one
  warning and ignored.
- A 0.2.10 `[fallback]` still reaches OMP for this version, written into the overlay as
  `retry.*` as before; `cataly config check` names the four OMP keys to move it to. Without it,
  hosted sessions use your OMP `retry.*` settings unchanged. Setup's `--fallback-*` flags and
  `model.set` fallback arguments are gone; model checks and spending guards remain.
- A headless Cataly chat or work session no longer stops for its model. When OMP runs another
  model than the one set, or the model cannot be checked, the session keeps working on what OMP
  runs, you are told once, and `cataly chat status` or the work session's status shows the check.
  Terminal (Tern) sessions keep their model hold and `cataly chat accept-model`, unchanged.
- Rust reconnect and restart paths share one capped backoff implementation, with their existing
  delays and reset windows preserved.
- Questions use OMP's `ask` tool and Cataly's existing form cards. The separate question and
  request ledgers are gone; their old database rows remain. The ops panel shows unanswered messages.
  On the first updated hub start, the requests a 0.2.10 lead left open go to Cataly once, with its
  restart notice.
- A question card goes to the thread your request came from, and its heading follows
  `[hub] language`. A recommended choice is no longer used on its own: set
  `[discord] form_default_after` to keep the old timed default (it was 3 minutes).
- Memory follows your OMP `memory.backend` setting. On the first updated hub start, existing
  `profile.md` contents are copied once into `[cataly] instructions`; the original and archives stay.
  If no instructions file was configured, Cataly creates one and records its path automatically.
  Profile tools and daily refresh are gone; `notes_hour` is accepted with a warning and ignored.
- Restart resumes the same OMP conversation and records only the resumed-work and unanswered-message
  counts. Model-written recaps and the onboarding conversation are gone. The digest when you come
  back after `[discord] away` stays. Stored onboarding consent is preserved.
- A completed Discord setup posts the ops panel and one fixed greeting in your home channel,
  in your configured language. It does not ask the model to greet you.
- Work-session cards and the ops panel now have an owner-only Stop button. Stopping interrupts
  OMP and keeps the conversation and files; an explicit reopen continues that conversation.
  The lead uses `work.stop` on the owner's message. The old pause/resume/park/abandon operations
  and step-receipt tools are gone; existing database records remain readable.
- Uncertain delivery no longer blocks later messages or idle sleep. A replay is attempted at
  most once with the original ID only when duplicate prevention or proven absence makes it
  safe. Telegram, Slack and an unconfirmed write to a live headless OMP session are not replayed.
  An uncertain ops-panel create is reconciled against the bot's history before another create.
  Manual delivery confirm/release commands and `lane.board-found` are gone.
- A new Discord setup enables voice when your private OpenAI key file is ready. Setup shows the
  call costs before you apply. Without a key you still get text chat, and so you do when the key
  file is open to others or the bot cannot speak in the voice channel: setup says why voice was
  not enabled. Existing installations keep their voice settings, and `--voice off` keeps calls off
  even if a key is present.
- Cataly is now licensed under the MIT License. Releases up to 0.2.10 stay available under
  AGPL-3.0-only. Contributions are licensed under MIT as well; the contributor licence agreement
  (`CLA.md`) and its pull request check are gone.
- A lead or lane started by an older Cataly extension refuses a model change from the ops panel
  ("update the extension and restart the session"); restart the session after updating.
- Browser and computer use are on by default. Cataly and work sessions now have OMP's `eval` tool
  (where OMP's `browser` and `computer` helpers run), and it asks you first only when your own OMP
  approval settings ask (under OMP's default it runs without asking). Set `eval = "ask"` under
  `[cataly]` or `[work]` to approve every run, or `eval = "deny"` to turn it off again. The
  setting takes effect when the hub restarts.
- The lead now does most work itself, with OMP's subagents for parallel parts. It opens a lane
  in its own thread only when you want the work in a thread, when it needs another PC, or for long
  repository work that should outlast a restart. Ask for a thread and you get one as before.
- The README is now in English and Korean only; the German, Italian, Japanese and Chinese pages
  are gone.
- The ops panel shows this computer's load, memory and disk as numbers only; they no longer turn
  the panel amber or red. You get one alert when the computer is low on free memory or disk and
  one when it has room again (`host.low`, `host.cleared`, under `[ops] alerts.pressure`), from the
  `health` job, or from the `pressure` job when no `health` job is enabled. A pressure alert card
  open when you update closes when the host has room again. The "ready for heavy work" and "busy
  again" notices and the high-load alert are gone. The `pressure` job's `alert_load`,
  `ready_load` and `max_sessions`, and its `pressure.alert`, `pressure.clear`, `pressure.ready` and
  `pressure.busy` templates, are ignored (`cataly config check` names them; delete the lines).
- New `pressure` defaults: memory is low below 10 % free, disk below 16 GB free; low memory
  clears at 5 points above that, low disk at 8 GB above. A `min_free_memory` or
  `min_free_disk_gb` in your file still applies.
- `cataly slot` is deprecated: for this version `cataly slot <name> -- <command>` warns and runs the
  command at once, without a slot; it goes in the next version. Run heavy commands directly, or
  one at a time with `flock <lock file> <command>`. `[coord.slots]` is ignored.
- `cataly transcribe` is gone; `[transcribe]` is ignored.
- Slack works only as the app's bot user. `[slack] role` is ignored, and the Slack token file
  needs `api=xoxb-…` (a member's `api=xoxp-…` token is refused). `cataly setup --slack-role` is
  gone.
- The hub no longer reminds lanes or tells you a lane is stalled or stuck. Instead, when a lane's
  turn ends without a report, what the lane last said in that turn is posted to its thread, once.
  A turn that made a report posts only the report.
- A lane posts text and attachments immediately. It names the owner or lead only when it needs
  a reply. On submission the thread shows each proof result and a masked excerpt; failed proof
  goes back to the same session. When every item passes there is no waiting period. Only the
  owner can confirm items that need a human or send them back for more work. A progress report
  0.2.10 still held back for 20 quiet minutes when you update is posted once when the hub starts
  again.
- `[lanes.oversight]` no longer does anything: `enabled`, `first_reminder`, `second_reminder`,
  `stall`, `busy`, `quiet`, `sweep` and `thread_quiet` are accepted and ignored, and
  `cataly config check` warns once for each. `objection`, `post_kinds` and `post_raw` are also
  ignored: a lane's reports and last words always post in its thread, and a 0.2.10 file with
  `post_kinds = []` or `post_raw = false` gets a warning saying so. Use command proof (30
  seconds by default, adjustable per item) or owner confirmation rather than the old issue, pull
  request, file, or web checks; a lane open at the update keeps its stored `file` check (a bare
  path passes when it exists, one with a hash or field waits for your confirmation).
- With `owner_alerts = false`, the alerts you are not told go to the lead, and
  queued launches are told to the lead again. A lane without a thread no longer posts its proof
  result in your home room; the lead hears it, and only a card you must answer goes there.
- With `[cataly] work_threads = "cataly"` a work session's thread is Cataly's: the hub posts none
  of the work session's reports or last words there (the report shows `held: Cataly's thread`);
  each wakes Cataly, which can include the report's local files in its answer or leave them unpublished.
  Every work session alert, urgent ones
  included, reaches Cataly too. The default (`"work"`) posts as above. (#487)
- Low memory or disk still raises an alert, but no longer stops the lead or a work session from
  starting. `[sessions] cap` limits session starts; workers keep their own caps. `[lanes] max`
  is ignored.
- Work sessions use the lead's fixed startup timing: 60 seconds per attempt, one notice at
  15 seconds, and retries on the same conversation within five minutes after a timeout and
  confirmed exit. `[lanes] start_budget` is ignored.
- Cataly no longer sets per-lane time, token or cost ceilings. Use OMP's cost or time limits if
  you want them. Lane priority, launch previews, close lessons and the pull request policy check
  are gone. Use a command check if your repository needs a policy check. `cataly config check`
  warns once about each retired setting (`ceiling_minutes`, `ceiling_tokens`, `ceiling_cost`,
  `[lanes.identities]`) that is still present.
- Your home folder now shows as `~` everywhere Cataly masks secrets (replies, posts and logs).
  Lane thread posts and claim evidence now mask secrets too.
- Discord and Slack now mark your message ⏳ when Cataly receives it and replace that mark with
  ✅ once the answer is posted. A Discord message 0.2.10 marked 👀 loses its 👀 too when it is
  answered. Discord also shows Cataly typing. Telegram marks a received message ✍ instead of 👀
  and still replaces it with 👌.
- The lead no longer gets a reminder a minute after your message is still unanswered; the answer
  posted at the end of its turn, and the reminder when a turn ends without one, stay.
- Work-session threads no longer carry `[working]`, `[waiting]` or `[done]` in their titles and
  are never archived. Run `cataly setup` once: it makes the forum `#cataly-work` in the Cataly
  category, and each new work session opens there as a post tagged 진행, 확인 필요 or 끝남. Without
  the forum, a work session's thread opens on your message as before, and the ops panel's lanes
  line shows where it stands. An older thread loses its status word the next time its status
  changes.
- Messages from other people are no longer reported to the lead after a while.
  `[discord] others`, `others_alert` and `others_drop` are ignored; `cataly config check` warns
  about them and they can be deleted.
- A rollback to 0.2.10 needs no config change: `#cataly-work` stays in `channels`, and 0.2.10
  treats it like any watched forum, reading your messages in its posts. It puts its status words
  back in front of a work-session thread's title at its next status change and archives one that
  finishes. One exception: the channel picker leaves `[discord] others` as it is, and 0.2.10
  refuses a file whose `others` names a channel missing from `channels`. If you stopped watching
  such a channel, delete the `others` line before you roll back.
- The store moves to schema 18 with three additive migrations (delivery retries, restart
  follow-ups and an index for the arrival-queue byte sum). The reader floor stays 11, so 0.2.10
  and earlier still open the store after a rollback.
- OMP 19.4.8 is now the newest tested release. 19.1.1 is still the minimum.

### Models

- The Discord ops panel's Models button lets the owner change the running lead or a lane to a
  suggested model or an exact `provider/id`, with an optional thinking level such as `:high` or
  `:auto`. Cataly checks the change with that session's OMP before it reports it, and saves it for
  the next start: the lead's `[lead] model` and `thinking`, a lane's saved model.
- Model selectors may name an upstream route (`provider/model@vendor`); the lead and lanes keep it
  across fallback and resume, and a lane's saved model keeps it too.
- A fallback now ends only when OMP is back on the configured model and route, not on the model
  alone. An explicit thinking level, `:auto` included, is kept through selection, fallback and
  resume.

### Browser and computer use

- `[cataly] eval` and `[work] eval` (`on`, the default, `ask` or `deny`). With `on`, eval's
  approval is your OMP settings', as for any other tool; a work session's subagents can run it
  when those settings let them. With `ask`, each eval cell asks you first, in every OMP approval
  mode; no approval covers the next cell. Approval cards show the cell's code in a code block. A
  work session's eval approval is posted as a card in its thread that only you can press (with
  `[discord] remote_approvals`; otherwise answer it with `cataly work answer`). Cataly may deny a
  work session's eval approval but never approve it. Under `ask`, a work session's subagents
  cannot answer an approval, so their eval calls are refused. Look-only work sessions never have
  eval. With `deny`, eval is hidden and refused as before, and Cataly and work sessions know to
  tell you how to turn it on. `cataly setup` shows the setting in its summary.
- Each launch now reads its `PI_PY`/`PI_JS` pins from the overlay file it names, so the pins always
  match that overlay, also on Tern and workers.
- Cataly's and work sessions' rules now say that they never spend, merge, deploy, publish or
  destroy data on their own through any tool, eval included; a work session's rule lists what
  spending covers (a saved reset, credits, paid overage, another account, provider or model).
  Their subagents, which OMP gives none of their parent's rules, now get a short rule of their own
  saying the same. A subagent started by an older Cataly extension does not get it until the
  extension is updated.

### Fixes

- `cataly status --install` now reads the install records only once to report the current
  and previous versions.
- Ops panel recovery no longer looks up the bot's ID again for every page of Discord history.
- Retrying an uncertain steering request now returns its saved receipt even after the work
  session's process exits, without sending the instruction again.
- When Cataly starts a new conversation after rollover, its handoff includes the newest 12
  unanswered owner messages even when more than 200 replies are owed.
- The OMP extension now selects the same hub socket as the CLI for relative environment paths
  and runtime paths containing multibyte characters near the Unix socket length limit.
- A full service-manager notification queue no longer hangs the hub at startup, shutdown or
  during watchdog pings.
- GitHub watches no longer scan the full list for each followed PR when checking closed or expired entries.
- The OMP extension's offline event buffer now stays within 1 MiB even for messages with multibyte text.
- Long Discord, Telegram and Slack posts no longer repeatedly scan the whole unsent text while
  splitting it into parts.
- Long runs of backticks no longer slow table rendering in Discord, Telegram and Slack posts.
- Message previews now stay within 2 KiB without splitting emoji or other Unicode characters,
  so long messages in any language reach the hub as valid text.
- When an OMP probe fails, session refusals show the time left until the next probe, not the
  original retry delay.
- A local OMP that closes its output early now gets the full 15 s to finish saving its
  conversation after its input closes, instead of being sent TERM after 1 s.
- npm can install the static Linux binaries on musl systems as well as on glibc systems.
- Voice status stays closing until the session summary is finished, instead of showing idle early.
- When an account usage refresh fails, the ops panel keeps the newest successful reading,
  including one from another refresh that finished in the meantime.
- `cataly events --follow --since` no longer replays older events when none match the requested
  time range, and keeps following new events.
- `cataly config check --file` reports an error for a missing file instead of validating defaults.
- Storing messages for earlier-conversation lookup reads only their own room's parent, so many
  watched rooms no longer slow down every saved message.
- The README on npm now links to the right documentation sections, including the 0.2.11 upgrade notes.
- A PR follower with no watched pull requests no longer fails when it cannot read the `gh` login.
- Closing a worker connection immediately after it starts no longer loses the close notification.
- Worker connections now queue at most 16 channels waiting to be accepted, rather than up to 33.
- Discord away digests now identify capped room and event listings instead of implying complete counts.
- The away digest lists Cataly's chat status changes under Sessions again, with older session
  records still shown and no duplicate chat warnings.
- Jobs with many remembered items do less work when looking up and listing their saved conditions.
- Worker bridge connections now recover from temporary socket accept errors; a permanent error
  ends the worker connection so the hub can reconnect.
- Proof commands that exit unexpectedly or time out now show complete stderr diagnostics ahead of
  stdout progress messages.
- Earlier-conversation recall now keeps the most relevant messages when the context line exceeds
  3 KiB, rather than dropping a distinctive match in favour of more common words.
- The ops panel reports unreadable work-session records as errors, without counting them as waiting for you.
- The ops panel and alerts use their embedded artwork without scheduling a blocking task on every
  refresh when no image files are configured.
- The ops panel now shows when cached usage was last read if refreshing it fails.
- `cataly setup` now says when a health or pressure job cannot be added because another job
  already uses its name, and keeps that job unchanged.
- Captionless Telegram stickers now reach Cataly as file attachments instead of blank messages.
- `cataly setup` now rejects `--approvals` and `--profile` for Telegram- or Slack-only setups
  instead of silently ignoring these Discord-only flags.
- Forms whose choices or text limits cannot be shown in Discord now stay local, with the command
  to answer them on the machine, instead of presenting unusable controls.
- Discord proof cards overtaken by a newer submission or work run now say they were superseded,
  rather than showing ongoing work or implying that the earlier proof passed.
- `cataly config check` now rejects event templates with a missing closing `}`, such as `{job`,
  and explains how to write a literal brace.
- Discord files whose attachment names would collide now get distinct names, also in captions and
  notices about files that could not be attached.
- Worker registration reports read errors without overwriting existing `known_hosts` or
  `authorized_keys` files.
- Opening a work session on a worker now warns when the hub checkout's local edits cannot be
  inspected. The worker still starts from the pushed commit.
- The follow-up session recovery notice after a rollback no longer calls it an update; if
  recovery is still unresolved after the last wait, the notice shows how to check its status
  instead of promising another result.
- `cataly worker update --json` now exits with status 1 when any worker's update fails, just
  like the text output.
- New unanswered messages and unfinished restart follow-ups are reminded even when older ones have
  used all three reminders; Cataly no longer sleeps while a reply reminder is still due.
- Short context previews of channel details and earlier messages no longer build a full one-line
  copy before truncating.
- A reconnected Tern session no longer takes input based on its old idle or working status while
  waiting for the bridge to report its current state.
- Slack now catches up missed group-DM messages on reconnect once it has recorded an explicit
  group-DM event, without reading unclassified private channel history.
- A work-session report recovered after restart keeps its request for a reply from you or Cataly.
- Health no longer marks an interval job stale just because a dry run or execution error
  followed a recent good live run.
- Message intake checks queue capacity without reading queued payloads, reducing delays when
  many messages are waiting.
- An acknowledged work-session reopen that retries and then fails posts one hold notice with
  its reason, rather than two notices in the work session's thread.
- Removed an unused internal work-session reopen flag; reopening still preserves the session history.
- Reopening or switching to a known work session in the terminal no longer reads every open work
  session's record to find it.
- Checking whether a session's mailbox needs attention is faster and uses less memory: wake and
  delivery-confirmation checks no longer load queued message texts.
- Short event and log previews are produced without scanning the full text of long messages.
- Routing incoming messages to work sessions no longer loads unrelated work-session records.
- `cataly events --follow` now exits cleanly when its output pipe closes, including with `--json`.
- On macOS, `cataly events --follow` now ends cleanly when the hub closes the stream, instead of
  reporting that the hub closed the connection.
- A saved timer that no longer parses after a restart can now be cancelled, freeing its name for reuse.
- Linux container memory headroom uses one usage and cache sample per cgroup level for both limits.
- The worker-disconnect test for an unconfirmed delivery now waits for the fake OMP to skip the
  session entry before dropping the connection, avoiding spurious CI failures.
- Refreshing or reloading settings while a scheduled probe or periodic job is running no longer
  counts that same run as a skipped overlap.
- Home backups no longer pair a stale config with a fresh store snapshot when the live config is missing or unreadable.
- `work.status` now tells you to reopen a running work session that was lost, rather than
  leaving its next step blank.
- Work-session status counts uncertain deliveries without loading queued message bodies.
- Voice shows only reports from the current run of a work session, not stale reports after reopen.
- Work-session status no longer shows a startup model mismatch after a live model change is
  confirmed.
- Delivering a job event to several destinations now reads its stored output once per batch,
  reducing database work and memory use.
- Stopping a stream job prevents its buffered output from producing events under a replacement job
  with the same name.
- Checking the OMP bridge no longer reads an oversized extension file in full.
- Work-session status now identifies a failed report read instead of saying there is no report, while
  still showing the other work sessions.
- Adding a new table to `config.toml` now preserves existing whitespace and line endings,
  including CRLF.
- Startup and model-check notices skip unnecessary session and recovery lookups, without changing
  when Cataly tells you about a hold or slow start.
- Rollback refusals now name the rejected settings in both your original config and the
  rewritten compatibility copy if the previous version rejects both.
- Setup now switches voice providers in configs with quoted TOML keys without rewriting
  unrelated settings.
- First Discord setup still sets up text chat when voice tuning flags are given but the default
  key is missing, unless `--voice on` explicitly enables voice.
- Cataly now recognizes `rc.10` as newer than `rc.2` when checking or installing a prerelease.
- A rate-limit delay too long for a `Duration` (for example `retry_after: 1e20` from a server or
  proxy) no longer panics the task that made the call: a Discord, Telegram or Slack relay, or a
  release check against GitHub. Such a delay now counts like any other wait over 60 s: the call
  reports a rate limit, and a Discord route or global limit holds until it runs out.
- A work session's report shown in its thread, in Cataly's wake line or in status no longer keeps
  pieces of terminal escape sequences other than colours: a window title, a hyperlink (OSC 8,
  which `ls`, `git` and `cargo` can print) or a character-set switch now goes whole. Before, only
  the ESC went, so `\e]0;title\a` read `]0;title`, and a hyperlink's address, query included,
  reached the thread. A link in a thread post also loses its user name and password:
  `https://bob:secret@example.com/r.git` is posted as `https://example.com/r.git`. A link with a
  `?` or `#` before its `@`, where a raw one in a password cannot be told from an `@` in the
  query, is posted as `[link removed]`.
- A setting you wrote over several lines in `config.toml`, such as a `[discord] channels` array
  with one channel per line, is now replaced whole when Cataly writes it (the ops panel's 📡
  Watched channels, setup's channels step and setup's other writes), on one line that keeps a
  comment you wrote after its last line. Before, only its first line was replaced and the rest
  stayed behind, so the file no longer parsed and the change was refused.
- A cron job whose hub was down long enough to miss 1,000 runs (about 17 hours for a job every
  minute) now still runs the occurrence due when the hub is back, as it does after a shorter stop.
  Before, the count of skipped runs stopped at 1,000 and the run due right then was lost too.
- A consumed one-shot job stays on hold after edits, including changes to its time or kind. To
  schedule another run, use a new job name.
- The shell rule against spending a saved reset now also catches the command behind a leading
  redirection such as `2>/dev/null` or `2>&1`. It no longer refuses a command that only quotes the
  refused one in single quotes or escaped backquotes, such as a commit message describing it,
  except in a value assigned to a variable or a line with a here-document or `$'…'` quoting, which
  it still reads as written.
- More of what Cataly tells you is in `[hub] language`: the result of an op it ran on your message
  (`chat.restart`, `update.install`, also when the update is finished by the next hub), a work
  session's updates in its thread and their `needs` mark, the files left out of a post, the
  pass/owner/fail marks on a submission proof card, the note on a message that held a room, and the
  refusals of question, stop and work-session buttons. Keys, IDs, ops, commands and the system's own
  error details stay as they are. Job event templates you did not reword stay English.
- Cataly's own tool calls no longer give up after 5 s. `work.open` took 7 to 14 s on a busy host,
  so the bridge said "Cataly did not answer in time: nothing was recorded or started" and "Retrying
  is safe" while the work session kept starting; a retry has a new call ID, so it was not
  deduplicated. The `cataly` tool now waits 60 s (`answer`, `hub.restart.result` and `avatar.set`
  keep their longer waits). The hub records every call of its run by its tool call ID, errors
  included: the same call ID again gets the first answer and runs nothing twice, and the new
  `call.result` op (`call`: the tool call ID) returns a call's own answer, waiting up to 50 s while
  it still runs. A call the bridge stops waiting for now says so with its call ID and
  `call.result`; the work-session tool, which has no such op, says to check before repeating.
  A stop word or `cataly chat interrupt` during any Cataly or work-session tool call now ends its
  wait at once instead of waiting for the hub's answer, so the longer wait never holds up a stop.

- A subagent's own bridge connection can no longer run its parent's Cataly or lane tool. The hub
  answers its tool calls with "a subagent has no Cataly tool"; its shell and model checks are unchanged.
- When the owner asks Cataly to check or report something after `hub.restart`, it can keep that
  follow-up across the restart and post the result back to the original request. The restart
  acknowledgment and the final result have separate delivery records. The restart runs even when
  the follow-up cannot be kept (the owner is told), and Cataly is reminded to post the result.

- A process a new Cataly or work session starts in its first moments (before the hub had saved its
  startup record) is now recognised as inside that session on the control socket. Before, the hub
  registered the session's OMP only after that save, so such a process could be taken for an
  outside caller: refused with its launch token, and without it treated as the owner.

- A global `[sessions] runtime = "tern"` no longer refuses work sessions on workers: remote sessions
  always run headless, and close/reopen or a hub restart keeps the runtime stored with the session.

- A new Cataly chat in Tern is no longer closed while it starts. Startup-record cleanup (run by
  work-session passes and worker reconnects) could come after Tern opened the block but before the
  bridge's hello, take that start for an abandoned one and close its block; the start then failed
  at its 60 s deadline. Records of starts this hub is still running are now left alone.

- An unpinned Cataly chat changes conversations at 56 MiB, once its current turn finishes. It
  saves a handoff naming the messages still awaiting a reply, keeps the original transcript, and
  takes new messages in the new conversation without replaying old input. This also brings back a
  chat whose transcript was already over 64 MiB. A finished automatic reply can still be read from
  the old transcript.
- Starting and stopping stream watches now reserve and return slots in the same order as their
  saved records. Exhausted watches stay listed without occupying one of the 16 active slots.
- Repeated uncertain deliveries to your chat share one notice. A failed notice cannot raise
  another one, and Cataly can review and verify deliveries through its own tool (`inbox`,
  `inbox.confirm`, `relay.recover`) instead of using commands its shell cannot run.
- `cataly setup --lead-model`, the owner's `model.set` and the ops panel's Models now change
  `[lead] model` through one writer. Setup and `model.set` keep the file's comments and spelling
  and an existing `[lead] thinking`, and they work on a lead written as an inline table or with
  dotted keys; before, such a file got a second `[lead]` table and the change was refused.
- A message to the lead or a lane that is in the middle of a turn now reaches it at its next tool
  step instead of when the turn ends. Before, a lane that worked for hours in one turn got the
  lead's messages only at the end, all at once, and after 6 hours the hub wrongly called a message
  "in doubt" and fenced the lane. Now a message is never called in doubt just because a turn runs
  long; only a real sign (the turn ended without it, OMP stopped, the session changed) does that.
  Nothing is sent while the session waits on a question to you, so a message never answers it.
- When you write to the lead again while it is still working on your last message, its one answer
  covers both: it is posted as the reply to your latest message, and the earlier one is marked done
  with no reminder about it.
- Lane alerts now reach you where you follow the lane: in its own thread, or in the room it
  started from when it has no thread. Your home room gets one only when the lane has neither, or
  when that post fails. `[lanes] owner_alerts` keeps its meaning: off, only urgent alerts reach
  you. A report, kickoff or recovery result that could not be posted in the thread is still told
  in your home room.
- Lane alerts read as one or two plain sentences in your `[hub] language`, like the hub's other
  notices: for example `lane-alerts: 확인 창의 답을 기다리고 있습니다.` Times, counters, the
  session and the reasons stay out of your copy; the lead still gets them.
- A question the lead records with no room or thread now goes to its request's room, or to the
  lane it names (`source: "lane:<key>"`): that lane's thread, else the room it started from. In a
  lead turn that lane events woke, OMP's questions and approval requests go to that lane's thread
  instead of the home channel. Home is used only when no room is known; an approval with no room
  is still denied. A lead turn started only by Cataly's own notices posts no text by itself, by
  design: the lead answers with its tool.
- After Claude refuses one message, the lead (or a lane) goes back to your configured model for
  its next turn. Before, OMP's fallback for a refusal stuck for good, so the lead stayed on the
  fallback model for a day although Claude was fine. A fallback because the model hit its usage or
  rate limit follows your OMP retry settings. The fallback notice distinguishes
  a return at the next turn from OMP-controlled recovery, the hub tells you
  when the configured model is back, and while a fallback lasts the panel and `cataly lead status`
  name your configured model first: `리드: 대기 · claude-opus-5-5 (대체 중: deepseek-v4.1-flash,
  Refusal (cyber))`.

### Timers

- Cataly can leave itself a timer: ask "remind me at 9 tomorrow to check the CI" and it sets one
  with its tool's `timer.set` (a note, and `at` as an instant with its offset or a delay such as
  `20m`, or `cron` with `zone` for a repeating one). When it comes due, the note comes back to
  Cataly as an urgent `timer.fired` event, waking it if it sleeps, and Cataly answers your
  message with a follow-up. `timers` lists them and `timer.cancel` removes one. Timers are kept
  in the store, so they survive a restart; one that came due while the hub was down fires once
  when it starts, saying how late it is. A timer naming your message keeps that message
  answerable past the usual seven days while the timer lasts.
  The event says the note is Cataly's own, not your word, and when it was set.
- Cataly's `answer` takes an optional `id`, only the one a timer's event names for that message:
  such an answer is a follow-up of its own, so the same text posts again for the timer's next
  occurrence and once for the same one.

### Stop words

- `[cataly] stop_words` (off by default), such as `["/stop", "멈춰"]`: send only one of them, on
  Discord, Telegram or Slack, and the turn under way stops at once instead of the message reaching
  anyone: in a work session's thread that work session's, elsewhere Cataly's. A reply says what
  was stopped, or that nothing was running. The conversation stays; only the current turn ends.
  It stops only a turn that was already running when you sent it, and only when it reaches
  Cataly within a minute of your sending it; otherwise it stops nothing and asks you to send it
  again.

### Discord

- Typing shows while the lead works on your message, renewed every 8 seconds, and stops when the
  turn ends, when the lead's session fails or stops, and after 30 minutes of one turn.
- Work sessions open in the work-session forum: the first watched forum that carries a status tag
  (`#cataly-work`, made by `cataly setup`). A work session opened from your message becomes a
  post there, starting with a link to your message; its status is the post's tag (진행 / 확인 필요
  / 끝남, or In progress / Needs you / Done), found by name in either language, and tags you added
  yourself stay.
- The ops panel's lanes line uses the same words as the tags (`레인: 진행 2 · 확인 필요 1`), taken
  from the stored work-session state.
- `[ops] banner` and `[ops] thumbnail` put your own PNG or JPEG images on the ops panel and its
  alerts instead of the embedded artwork (1024×341 banner, 512×512 thumbnail, up to 8 MiB each).
  A file that cannot be used falls back to the embedded image and is logged once; `cataly config
  check` names it. An image changed while the hub runs is uploaded to the panel already posted.
- `[discord] presence = "auto"` (default `"online"`, unchanged) makes the bot's presence follow
  Cataly, with its state as the custom status (`Cataly: 작업 중`): online while it runs, idle while
  it starts or sleeps, do not disturb while it is held or failed. A turn starting or ending shows
  within about 15 seconds; a change with no turn behind it (held, starting, asleep) can take up to
  about 45 seconds while the hub is otherwise quiet. Everyone who can see the bot sees the status.

### Voice

- Discord voice can run on Google's Gemini Live API (`[voice] provider = "gemini"`, default
  `"openai"`), set up with `cataly setup --voice on --voice-provider gemini`: `gemini-4-live`, the
  voice `Kore`, and `gemini-3.5-flash-lite` for the session summary, on a Gemini API key in
  `secrets/voice-key`. The speech model calls `read_status`, `leave_note`, `pass_to_cataly` and
  Google Search itself; there is no backend model. Gemini's token usage counts toward the
  spending cap at `live_prices` (audio and text apart, every turn's report added up, as Gemini
  bills), and each search query at `search_price`. A connection Gemini ends after about ten
  minutes is resumed on a new one without a break, and a sliding context window carries a call
  past Gemini's 15-minute session limit. A refused setup or key holds voice with Gemini's reason.
  `--voice-provider openai|gemini` on a later run switches the models, voice and prices and
  drops the other provider's keys; `cataly voice status` names the provider.
- Discord voice works through Vercel AI Gateway and other gateways that serve GPT-Live (#476):
  the OpenAI model keys take `provider/model` names (`openai/gpt-live-1`), and
  `[voice] delegation = "client"` (default `"responses"`) has voice run `backend_model` itself
  through the gateway's `/v1/responses` when GPT-Live announces a delegation, with the same tools
  and caps, then hands the answer back for GPT-Live to say. Set `api_base` to the gateway and put
  its key in the key file.

### Workers on the ops panel

- A worker no lane keeps connected is checked every 10 minutes (`[workers.<name>] check`, jittered,
  one at a time): the hub connects, reads its Cataly, protocol, OS and OMP versions and its load,
  free memory and disk, and closes the connection again. A lane's connection is never checked over
  a second one. The panel shows such a worker as "쉬는 중 (연결 가능)" with its figures, its details
  show when it was last checked, and pressing its details button checks it at once.
- A worker whose connection ends while nothing runs on it stays idle instead of turning offline; a
  worker is offline only when its connection or check failed, or its connection dropped under a lane.

### Workers

- `work.open` takes `workspace: "empty"` with a named `worker` (and no `cwd` or `worktree`)
  for a work session that needs no repository. It runs in `<worker root>/lanes/<key>/work` with
  the worker's OMP setup, and its proof commands run in that directory on the worker. The directory,
  its files and the session are kept after close, and reopening resumes them there. The worker's
  state filesystem needs user extended attributes. With `workspace` omitted, a work session on a
  worker still uses a worktree at a pushed commit.

### Setup

- `cataly setup` now creates `#cataly`, `#cataly-ops` and the forum `#cataly-work` inside a
  `Cataly` category (#278). The category is made once and found by its name on every later run.
  Channels that already exist stay where they are: setup moves nothing, renames nothing, and makes
  no category when there is no channel to create. When Discord refuses the forum, setup says so and
  carries on. A channel you deleted is made again in the category its partner channel sits in, so a
  category you renamed is kept and not doubled by a new `Cataly`. When the bot may not create
  channels in that category, setup stops, names the category and says where to grant Manage
  Channels.
- A work session opens in `#cataly-work` only when that forum shows it to exactly who sees the
  message it started from: the same server and the same channel permission overwrites. From a
  channel whose permission overwrites differ from the forum's (a private channel, say), a DM, or
  when the forum is gone or lacks one of its three status tags, the thread opens beside the
  message. When only the forum is missing, setup makes it beside your home channel, so a server
  with two categories named like Cataly's still sets up.
- The npm packages name [cataly.dev](https://cataly.dev/) as their homepage, and every README links
  to it.

### The owner's word now does it

- The new `persona.set` op of Cataly's tool sets Cataly's name and a few lines of personality
  from chat (#278). It runs only on the owner's own message, once per message. The name must be a
  word of that message and the personality text whole sentences or whole lines of it, copied word
  for word (a fragment such as the part after a comma is refused, since it can mean the opposite),
  so Cataly adds nothing of its own, and its answer shows you the saved words. Both go into one marked block of the `[cataly] instructions`
  file, so no new setting exists: the rest of the file stays as you wrote it, and without
  `instructions` the first `persona.set` makes `lead-instructions.md` in the state directory and
  points the key at it through the same config writer `cataly setup` uses. They reach Cataly
  when its session next starts.
- The new `avatar.set` op of Cataly's tool sets the bot's avatar and the application's icon from
  an image the owner attached to his own Discord message (#278). Cataly names no address: the
  hub reads that message from Discord, accepts it only as the owner's own, and downloads the one
  JPEG, PNG or GIF attachment only from Discord's CDN. The address of the first request and of
  every redirect is checked, and the whole operation has one deadline (90 s) that cancels the
  download. A change Discord may have made but did not confirm is told as uncertain, with no
  advice to repeat it. The image is recorded in `discord-profile.json` as the owner's choice, so
  `cataly setup` keeps it.
- Looser rules (owner decision of 2026-12-07). Cataly, work sessions and their subagents may
  clean up what they made themselves for the task (scratch files, build output, their own
  branches and worktrees once merged or dropped); anything else still needs your word. One
  message of yours to merge, deploy or post covers every target it names or that meets a
  condition it sets ("merge these when CI is green"), never more. Cataly follows and unfollows
  the PRs it opens or works on by itself (`pr.follow`/`pr.unfollow` no longer need your message),
  so their feedback and checks reach you. Someone else's question that reaches Cataly (a Slack
  member you allowed) may be answered with what is not your private matter; Cataly still acts
  for no one but you.

### Gemini through the Antigravity CLI (optional)

- `docs/gemini/` holds an OMP reviewer agent (`reviewer-gemini`), an OMP skill (`gemini-task`) and
  the script they call (`agy-run`), for owners with a Google AI Pro or Ultra plan. Each call hands
  one whole job to the unmodified Antigravity CLI in headless mode (`agy -p`) and takes back only
  its result, which the Antigravity terms allow; agy is never used as a model behind OMP's own
  loop. Reviews default to Gemini 4 Carbon and move to Gemini 4 Neon only when Carbon cannot be
  used; tasks default to Gemini 4 Neon. Reviews run in a throwaway clone of the repository. Every
  run keeps shell commands inside agy's terminal sandbox, turns off AI credit spending and denies
  publishing commands; on Linux with bubblewrap, agy runs inside it, which also lets agy's sandbox
  work where AppArmor restricts user namespaces. Nothing in Cataly changes; see
  `docs/gemini/README.md` to install the files.

### Prompts and front page

- The lead's and lanes' guidance is shorter. Rules the hub already enforces (who may speak to
  you, pausing, look-only lanes, saved resets) and rules OMP already follows are gone from it; the
  spending and quota rule is one line. A lane's guidance is now only how to use its tool, eval
  approvals, and the owner's-word and quota rules. Messenger setup is explained by `cataly setup`
  and `docs/config.md` only.
- The README and its diagrams are written anew: what Cataly gives you, how it fits together, and
  what it does not do.

### Performance

- Confirming that a running session took a written batch looks for the batch's marker in its
  session file without also proving the marker absent, which read and parsed the whole file; the
  full search runs once that process is gone, when absence decides. The marker scan also uses the
  standard library's substring search. On a 45.8 MB lead transcript a check while the marker is
  not there yet takes 268 → 41–46 ms of CPU, one that finds it near the end 46 → 8 ms (checks repeat
  every 5 s, and shortly after each user message, until the batch is confirmed); a full search for
  a session that is gone 268 → 94 ms.
- A work session's turn start and end no longer rewrite its record when nothing in it changed:
  with the fake OMP, a message to a running work session took 6 store commits (each a durable
  `fsync`), now 2; its record was rewritten 4 times unchanged, now not at all.
- The work-session pass (every minute and on every work-session change) finds the lane that
  keeps a startup receipt through the existing handle index instead of reading every lane record
  once per receipt, which grew with the square of the hub's history. On a copy of a hub with 42
  lanes and 24 receipts: 1,200 → 623 store pages read and 5.0 → 0.3 ms of SQLite CPU a pass.
- The work-session pass (every minute and on every work-session change) looks for lanes to bring
  back after a worker drop among open lanes only, instead of reading and parsing every lane ever
  opened: on a copy of a hub with 42 lanes, 3 open, 233 KB → 14 KB of records a pass.
- A Discord answer other than a 429 is no longer parsed a second time to look for the global rate
  limit flag: one parse less for every REST answer, about 0.55 ms of CPU for a 100-message history
  page (catch-up reads at least one per room).
- Each headless session asks OMP for the events it acts on only (`set_event_filter`), so OMP no
  longer sends the streamed `message_update` and `tool_execution_update` frames, each repeating
  the message or output so far, which the hub read, parsed (about 5 ms of CPU per MB) and dropped.
  One answer of 2,000 characters in 8 deltas on stock OMP 19.1.1: 28 frames and 37,641 bytes on the
  pipe → 12 frames and 6,892 bytes. An OMP that refuses the command keeps sending everything.

### Removed

- Named slots: `cataly slot`, its queue, the `lane.slots` op and `[coord.slots]` (accepted and
  ignored with a warning).
- `cataly transcribe` and `[transcribe]` (accepted and ignored with a warning).
- The Slack member role and `--slack-role`; `[slack] role` is accepted and ignored with a warning.
- The pressure job's load alert, ready and busy notices and session maximum: `pressure.alert`,
  `pressure.clear`, `pressure.ready` and `pressure.busy` are no longer emitted, and their templates,
  `alert_load`, `ready_load` and `max_sessions` are accepted and ignored with a warning. A low host
  is told as `host.low` and `host.cleared` by the `health` job's `host` check, or by the pressure
  job when no `health` job is enabled.
- Any key under `[coord.planner]` other than `notes_hour` and `queue_expiry` is accepted and
  ignored with a warning, whatever its name.
- Per-lane ceilings (`ceiling_minutes`, `ceiling_tokens`, `ceiling_cost`), the `lane.ceiling` op,
  lane priority, launch previews, close lessons, `[lanes.identities]` and the `pr_policy`
  completion check. Retired settings are accepted and ignored with a warning; a lane record keeps
  the old fields for one version. A launch 0.2.10 queued with a `pr_policy` check is held as
  refused with the reason, and the lead is told once to queue it again with a command check.
- The memory and disk hold on session starts and `[lanes] max`; `[sessions] cap` is the one start
  limit. `[lanes] start_budget` is ignored; lanes use the lead's start timing.

## 0.2.10 (2026-11-30)

### Upgrade notes

- The store gains two indexes (schema 15). They are additive: after a rollback, 0.2.9 and 0.2.8
  still open the store.
- Workers are updated by `cataly update` from this version on. The update from 0.2.9 itself runs
  0.2.9's `cataly update`, which does not do that yet: once you are on 0.2.10, run
  `cataly worker update` once.
- A lead whose transcript already names a temporary directory such as `/tmp` needs one
  `cataly lead start --fresh` after updating (#422).
- OMP 19.4.0, the latest release, is now the newest tested release. 19.1.1 is still the minimum.
  OMP 19.4 tells the lead about MCP tools that connect mid-conversation through a notice instead
  of a new system prompt; Cataly's tool report already matched it.

### CI

- CI now follows each new OMP release. After the nightly run on main, a release newer than the
  newest tested one (`TESTED`) that passed the contract suite on all four targets gets a pull
  request that marks it tested, so `cataly health` stops calling it untested. One that failed on
  any target gets the issue "OMP vX.Y.Z breaks the contract suite", with the failing tests,
  targets, run link and log excerpts. An open pull request or issue for that release is updated,
  never duplicated. All targets of one run now test the same latest OMP release.
- Releases are lighter. The release workflow reuses a green CI run of the tagged commit instead
  of running the whole test matrix again (it still runs it when there is none), and ends once the
  four binaries are built twice, compared and uploaded with their digests. The owner then runs
  `sh scripts/publish.sh <version>`: it checks those digests, signs on his machine, tests a fresh
  install and an upgrade, and publishes the GitHub release and the npm packages. Every step can
  be run again after a failure.

### Workers

- `cataly update` now updates your other PCs too. Once the new hub is up, it has each enrolled
  worker run its own `cataly update` for exactly the hub's release, one at a time, and the command
  ends with each worker's result. A worker running a lane keeps its turn: the update is installed
  and applies once the worker is idle. A worker on another protocol, or installed with npm or Bun,
  is named with the command to run there. A worker is never updated past the hub. The new
  `cataly worker update [name]` does the same on demand.
- The ops panel shows each worker's Cataly version, with a "자세히" button beside it: state and
  reason, version, a pending update, the last update result, protocols, OS, OMP, lanes, last seen,
  repositories and Tailscale. Workers past the first four are picked from a list.

### Fixes

- While the lead had background work running (such as an `async` bash job waiting until
  midnight), its answers reached Discord, Telegram or Slack only when the owner's next message
  arrived. OMP ends such a turn with a non-terminal `agent_end` that only awaits that work
  (`awaitingAsyncWork`); the relay now posts the turn's answer at once, and a later turn the work
  starts is posted as before. Until OMP settles, the lead still counts as working for
  `cataly lead status`, stop and update, so the work is never cut off. (#434)
- After an interrupt stopped a chat or work session turn that owned a background job, the session
  kept showing `working` and its inbox stopped delivering: OMP ends that turn awaiting the job,
  and once the job finishes it folds the result in without starting a turn. A turn the hub itself
  interrupted is now idle as soon as nothing streams and nothing is queued, so the waiting
  messages go out, and `cataly chat status` says the job is still running. Until OMP settles the
  session still counts as busy for stop without `--force`, update, idle-sleep, rollover and a work
  session's close, so the job is never cut off; once it settles, with or without a turn, they go
  ahead. A turn that awaits background work without an interrupt still counts as working, as
  before, and a terminal session's `interrupt` that finds a turn awaiting such work no longer
  shows it idle, nor does a second interrupt of the same turn release it. (#486)
- A headless lead or lane showed `unknown` for its whole turn, so a message sent mid-turn waited
  for the turn to end, steering was refused, and `cataly lead stop` and update did not see it as
  busy. The session now reads its state back when a turn starts and shows `working` (#334).
- On macOS, `cataly service refresh` (which update runs) no longer leaves the hub's launchd agent
  removed when launchd refuses the rewritten one: the previous agent is put back and loaded, and
  the error says so. If that fails too, the error gives the command that loads it (#408).
- A lead or lane started in the home directory now resumes its own session; OMP had moved it to
  a temporary directory, so the resume check refused it (#422). A lead whose transcript already
  names a temporary directory needs one `cataly lead start --fresh`.
- Telegram now shows the lead's markdown as formatting (bold, italic, code, code blocks, links)
  instead of raw asterisks and backticks, in answers and in posts. A long message is split without
  breaking its formatting, and a part Telegram refuses to format is sent again as plain text, so
  nothing is lost (#421).
- `cataly setup` made new `#cataly` and `#cataly-ops` channels when the ones in the config had been
  renamed, and moved the lead and the ops panel there, leaving the old channels and their history
  behind. It now keeps the channels the config names by their IDs, whatever their names. It makes
  one again only when Discord says it was deleted, and says so; when Discord cannot be read, setup
  stops and changes nothing (#418).
- A lead held for its model (or a session with its goal paused) no longer gets a new wake
  recorded and dropped over and over, which could add thousands of database rows a minute until
  the hold was lifted. Its messages now wait without any retry, and go as soon as it can take them
  again, for example after `cataly lead accept-model` (#409).
- On a slow host, the ops panel's first post after a hub start could show no workers and the lead
  as off, until its next update at least a minute later. The panel now waits until the hub knows
  the lead, the lanes and the workers, so its first post shows them.
- Stopping the hub cut off a Discord, Telegram or Slack post that was under way whenever the rest
  of the stop finished first, leaving the post "may already be posted" (Telegram and Slack then
  gave up the rest of that answer). The stop now waits for that post and its record, at most as
  long as it waits for the lead to close (30 s). No new post starts meanwhile.
- Over WebRTC, the audio that waits for a voice session to start (the speech that woke it, or the
  last 3 s while the session starts) now starts going out with its first 20 ms. Before, nothing
  went out until all of it was encoded, so on a busy PC the model heard it later and then got
  more than 3 s at once.
- In a voice call on a busy PC, talking over the reply for 0.4 s could leave it playing, and 0.2 s
  of speech could fail to wake a session. Speech was timed by when its 20 ms frames were handled,
  so frames that queued behind other work and were handled together counted for less than they
  held. Speech is now counted by the audio heard.

### Removed

- A quota job's old `hold` line is still accepted and `cataly config check` still warns about it,
  but the hub no longer deletes the line at start and `cataly health` no longer lists it (#303).

### Performance

- The shell veto, model checks and session hellos find their lane through a new store index
  instead of reading and parsing every lane ever opened, so they no longer slow down as lane
  history grows: with 10,000 lanes, 350–680 ms → under 2 ms a lookup (debug build) (#306). The
  index is added on upgrade; a rollback to 0.2.8 still opens the store.
- A delivery round no longer loads every queued owner message (up to 256 MiB a relay) before it
  starts: it reads the queue's order, then each message when its turn comes, so a held room's
  backlog stays on disk and the round holds one message at a time. Checking whether anything is
  queued no longer reads the messages either. A message that left the queue while the round ran
  is no longer handed off (#306).
- A session's status no longer copies the text of its last 40 output entries each time it
  changes: status updates share one list of them until new output arrives, and even then the
  entries' text is shared, not copied. With 40 full entries, 22.9 µs → 43 ns a status update
  (debug build). `status` and the lane read show the same entries (#306).

## 0.2.9 (2026-11-29)

### Upgrade notes

- `cataly setup --service off` now writes `[setup] service = false`, so a later plain
  `cataly setup` leaves the service off until `--service on` or `cataly service enable` (#346).
  A 0.2.8 or older hub refuses a config with this key: before you roll back, delete the line.
- `[lead] lane_threads` is new (#318). A 0.2.8 or older hub refuses a config with this key: before
  you roll back, delete the line.
- `[lead] answers` is new (#407). A 0.2.8 or older hub refuses a config with this key: before you
  roll back, delete the line.
- New setting `[lanes] owner_alerts`. A 0.2.8 or older hub refuses a config with this key: before
  you roll back, delete the line.
- Stopping the hub's systemd user service now stops the hub alone first (`KillMode=mixed`, as
  launchd already did). The hub closes the lead, lanes, jobs and stream jobs itself; whatever is
  left once it exits is killed. Before, they all got the signal at once and could end before the
  hub knew it was stopping. `cataly update` and `cataly rollback` rewrite the unit before they
  start the hub. After `cataly update --no-restart`, or a switch through install.sh or npm, run
  `cataly service refresh` once.
- Settings of removed features are accepted and ignored: `[lanes.shell]`, `coord.board`,
  `[[coord.publish]]`, `[coord.review]`, `[coord.events]` and the planner's `enabled`,
  `interval`, `max_open`, `max_starts`, `import_label` and `decision_label`. `cataly config check`
  warns once for each ("belongs to a removed feature: it is ignored and can be deleted"); the
  config still passes. `[coord.planner] notes_hour` keeps working.
- A stream job's over-long line no longer shows the saved file's path in the event line. The
  event names the file as its body instead: `(body in …)` in the line, `body:` in
  `cataly events`. Anything that read the path from the line must read the body. The file is now
  removed with its event when store maintenance drops it (after 7 days, keeping the latest
  1,000 events); before, these files were never removed.
- `[lanes.oversight] enabled = false` now turns off only the reminders, the stall alert and the
  stuck alert. It also used to stop lanes closing after the objection window, dialog notices, cost
  and time ceilings, delivery of held messages and progress posts to the thread; those now run.
- Cron jobs with a step in a day field, like `0 0 */2 * *` or `0 0 * * */2`, ran every day; they
  now run only on the stepped days. The two day fields combine as in standard cron: when either
  starts with `*`, both must match, so `0 0 */2 * mon` now fires only on odd-day Mondays, fewer
  days than before. A saved next run on a day the new rule excludes moves to the next valid day
  instead of firing. The search covers 40-year gaps between rare date-and-weekday matches, such as
  leap-day Sundays from 2088 to 2128 across the non-leap year 2100.
- A stream job whose restarts are used up stays ended across hub restarts. It used to start again
  with a fresh restart count every time the hub restarted. It is listed as exhausted, with its
  last exit, until you stop and start it. A child that ends while the hub itself stops does not
  count.
- Lane launches queued behind another lane (`after`) stay held and can be cancelled; they never
  run early.
- A lead already held with "300 s recovery episode has no startup and cleanup budget remaining"
  needs one `cataly lead start`, as the hold says. No other step is needed: the store is
  unchanged, and a store with such an episode recovers on its next wake.
- Worker PCs need their own update. After `cataly update` or `rollback`, and in `cataly status`
  and `cataly health`, the hub names each worker whose last `hello` reported an older protocol
  or version ("다른 PC box는 아직 0.2.6이에요. 그 PC에서 `cataly update`를 실행하세요.");
  `health` warns when that worker's lanes are held. The hub keeps the `hello` of a worker it
  refused as incompatible, so it knows its version. A worker never reached is reported as
  unknown, never as outdated. Nothing is asked of, or installed on, a worker for this.
- The ops panel is posted again once, as a Components V2 message, and the old embed panel is
  deleted when the new one is up (#312). Discord never turns a V2 message back into an embed, so
  the new panel has its own board record (`panel:<channel id>`) and the old one's record goes with
  it: after a rollback to 0.2.8, that hub posts its own panel again and the 0.2.9 panel stays
  behind, no longer updated; delete it by hand. A panel in doubt is now named to
  `lane.board-found` as `panel:<channel id>`.
- Rolling back to 0.2.8 keeps working: the store schema only gains one column for an answer's
  files (#310), which 0.2.8 ignores (an answer still being posted at that moment posts the line
  naming its files without them), and the retired lane record fields are still written for one
  more version.

### The owner's word now does it

Ask once and the lead acts in that turn, without asking again. It tells you its worries in its
answer (red CI, unsent work, cost, what a restart interrupts). Only your own message counts: one
you sent, that Cataly handed to the lead, in your own words. A stranger's message, a forward, a
quoted message, an attachment alone, or text from a tool, page or memory does nothing. On its own
the lead never spends, deletes, publishes, merges or deploys. A refusal names what was blocked,
why, and what to say. The lead sends you to a terminal only for the Discord Developer Portal,
pasting a token and inviting the bot. The lead's and lanes' instructions now say this one thing.

- **Update Cataly** ("update"): once its reply has gone out, `cataly update` runs on its own,
  waits for busy lanes, installs the newest release and starts the hub again, which tells you the
  new version. A second update while one is under way is refused; one that does not go through
  tells you why. If it stops the hub and then switches back or needs attention, the next hub says
  why through the usual update notices, once, even when the version is unchanged or release checks
  are off. The release notice now says to ask for it; `cataly update` in a terminal still works.
  Its log is `<state>/logs/update.log`.
- **Restart the hub** ("restart the hub"): right after its reply, even while lanes work. It says
  which work that interrupts, and lanes come back on their own. It goes through the Cataly service
  (systemd or launchd), which stops and starts the hub in order, as a restart from your terminal
  would, and the lead comes back on the same conversation. Without the service the hub restarts
  by itself.
- **Restart the lead** ("restart yourself"), **reload the config** ("reload the config"), **turn
  a job on or off** ("turn off the backup job"), **follow or unfollow a PR** ("follow PR 412"),
  **release a held room** ("release this room"), **restart voice** ("restart voice").
- **Set the lead's model and its fallback** ("use opus, with sonnet as the fallback").
- **Add a worker** ("add my laptop as a worker").
- **Use a saved usage reset** ("use a usage reset"): `omp usage reset`, at most once per message.
  The lead never spends one by itself.
- **Show a secret as is** ("show it as is"): the lead masks secrets in replies; this sends the
  unmasked text to you alone in a Discord direct message, never in a shared room.
- **Show files** ("show me the mockup", #310): the lead's answer attaches files from its working
  folder or an open lane's, on Discord, right after its text: up to 10, 24 MiB together, posted
  once like the answer. Hidden, secret-named and dependency folders, other file kinds and text
  holding a secret are refused. Lanes attach their own files (screenshots, mockups) to their
  reports in their Discord thread.
- **Create your owner notes**, and **let the lead pick** ("you decide"): it chooses for an open
  question and records that you said so.
- **Lane overrides**: close a lane despite unsent work or failed checks ("close it, I merged it
  myself"); open one past the lane count or a pressure hold ("open it anyway"); restart a live
  lane now ("restart that lane"); raise or remove its cost ceiling with `lane.ceiling` ("raise its
  ceiling to $20"), after which its conversation reopens with the new OMP cap. Work stays safe:
  the new cap and the restart are saved before the old process stops, and its worktree, session
  and spending limits hold. Without your word each limit holds as before. A clean local-only
  repository no longer blocks closing just because it has no remote.
- Voice requests for these are answered through the lead's own tool instead of a blocked shell
  command.
- Fewer refusals for small things: work you ask for during onboarding (lanes, questions, jobs)
  runs, and onboarding only keeps the lead from reading a tool's data before you allow it. The
  lead can ask a question without options and take your free answer. A lane's claim with a local
  path in its evidence masks the path instead of being refused; a lane whose goal OMP refuses
  starts anyway with a warning; answers to a lane's dialog over 64 KiB are accepted.
- The lead and lanes can run `cataly` commands in their shell, such as
  `cataly slot build -- cargo test` and `cataly health`; a session's owner-only commands are still
  refused. Shell rule 0 now refuses only spending a saved usage reset (`omp usage reset`, or
  turning on auto-redeem with `omp config set`), and only where the line really runs it: a `grep`,
  a commit message, `find` or an `if` that merely mentions it passes. Its refusal says why and
  what to tell the owner.

### Options

- `[lead] lane_threads = "lead"` (#318): your messages in a lane's Discord thread go to the lead
  like any other message, with a line naming the lane, instead of straight to the lane. The lead
  answers you there, the reply is owed like any other, and it passes the lane its part with
  `lane.send`, so a lane busy with a long task no longer leaves you unanswered until its turn
  ends. Two lanes claiming one thread no longer hold the message in this mode; the lead is told
  both. Replies and presses answering the lead's questions go to the lead as before. The default,
  `"lane"`, keeps today's routing.
- `[lead] answers = "tool"` (#407): the lead posts its answers itself. Cataly then posts no turn
  text on its own; each message handed to the lead says to answer it with `cataly_lead` op
  `answer`, which posts it like an automatic answer (masked, split, once only, into the thread
  started from your message or a room the lead names) and settles the owed reply. The same answer
  again posts nothing new; later calls add follow-ups where the answer went, also after a restart.
  A late answer still settles a message let go, and a message in doubt can still be answered.
  Reminders and the stop notice name the op. A change applies from your next message. The op also
  works with the default, `"final"`, which keeps posting the turn's final message. Discord,
  Telegram and Slack (on Slack only where your message is). Known limit: an approval the lead's
  run asks for after it has answered your message goes to an earlier message still unanswered, or
  is refused when there is none.
- `[lanes] owner_alerts` (default `true`) chooses whether every lane alert also posts to your home
  room. With `false` only urgent ones do (held starts and turns, reached ceilings, waiting dialogs,
  deliveries in doubt, stalls); the rest reach only the lead, which decides what to pass on.

### Removed

Nobody used these; the core (your message, the lead, its result, your approval) does not need
them.

- Lane shell deny/allow patterns and one-attempt grants. OMP's own permissions and the built-in
  spending rule stay. Shell checks no longer fail just because a lane is busy.
- Lane launches after another lane (`after`). Waits for an offline worker still start when the
  worker returns.
- The separate lane board posted to chat rooms. The ops panel, lane status reads and voice reports
  stay.
- Published files (`lane.publish`, `lane.files`) and learned rules (`lane.rule-*`). The lead
  shares files as you ask, and OMP's memory keeps lessons. A worktree that holds a file published
  earlier is still kept when its lane closes, so its public link keeps working; the check now
  resolves a worktree opened through a symlink and keeps it when the path cannot be resolved.
- The hourly planner and work items (`lane.item-*`, `lane.plan*`). It woke every hour and never had
  work to do; the lead plans with you instead.
- The paid PR review (`lane.review`), the merge check (`lane.merge`) and lane event commands. When
  you tell the lead to merge, it merges with `gh` as OMP does and tells you about red CI or a
  missing review in its answer.
- Fixes made earlier in this release to those features went with them: the board's path and link
  cleaning, the review's 5-second bridge timeout, the planner's reuse of a finished lane key, and
  the merge check's paging of check runs.

### Fixes

#### Lead

- A quota-blocked lead stays blocked after its sleep or a restart. The block was kept only in the
  running session, so after a sleep or restart hub notes and other automatic input reached the
  model again without your decision. It is now stored; only your messages reach the lead until one
  of its turns completes.
- A lead held after too many crashes stays held across hub restarts and updates, even with
  autostart. Only an explicit `lead start` clears the hold and resumes its conversation.
- Lanes could fill the session cap while the lead slept or was stopped, so the lead then ran past
  the cap. The lead's slot is now reserved while `[lead]` is configured; the cap never refuses a
  lead start or wake.
- A lead whose hold was lifted without `cataly lead start` (as 0.2.8's repair of the false
  "ambiguous lead binding history" does) could be held again by the first message that woke it,
  with nothing tried: the wake reused a recovery episode an earlier start had left open. A start,
  wake or restart now continues an episode only while its 300-second window is open; otherwise it
  begins a fresh one, resumes the conversation and delivers the message. A held or cancelled
  episode still waits for you. Lanes follow the same rule; a reopen fenced for its model ends its
  episode, so a later exit gets a fresh retry window.
- A refused resume no longer uses up the 300-second recovery window. The wake used to open the
  window, check the conversation again, and retry every 30 s after a refusal, until the lead was
  held after 211 s with nothing tried. The conversation is now checked once, before the window
  opens, and a refusal holds with its real reason.
- Hold texts (the hold notice, the update result, `cataly lead status`, `cataly health`), the
  last-attempt line of `cataly lead status` and the model-unverified notice no longer quote
  internal reasons. Each says in plain words, in `[hub] language`, what happened and what to do;
  the raw reason stays in the log and in `--json`.
- The lead's answer is no longer lost when its turn runs past 30 minutes (subagents, long tool
  calls), nor is a message waiting behind such a turn. While the lead's turn runs or waits on a
  dialog, a message keeps waiting for its answer. A message is given up only once it and the end
  of the lead's last turn are both 30 minutes old, also across intake and hub restarts. A lead
  that faulted, or whose goal is blocked by its budget, keeps nothing waiting. Discord, Telegram
  and Slack alike.
- The lead's answer no longer lands in the lane thread made from your message, ahead of the
  kickoff, when the lane's record is saved at that moment. Open lanes are now read in the order
  `lane.open` writes them, so the answer stays in the channel.
- An approval the lead raised while your message was being handed to a lane in its thread could
  reply to the lane message; typing and answer bookkeeping also counted lane messages. Only
  messages handed to the lead now wait for the lead's answer.
- Request notes over 16 KiB are refused instead of silently cut while reporting success; automatic
  question notes are skipped when the notes are full. Open request and question lists no longer
  stop at 200 items, and recovery summaries count every omitted item in "and N more".
- Resuming another session in a Tern lead could keep the lead's tools. The bridge now checks the
  destination's identity, revokes unrelated sessions' tools and role, and restores terminal control
  on returning to a known session. New sessions, forks and branch/btw continuations keep their role
  and save their new identity; lost continuation replies are replayed on reconnect; returning lanes
  reconnect by their session marker. Transcript aliases, copies with a new path and OMP transcript
  moves that link back to the stored path are recognized.
- A session whose first bridge hello timed out or lost its connection could stay disconnected for
  good. It now retries with backoff, keeping its launch identity until the hub answers. An
  explicit refusal leaves it inert, and so does a refused reconnect (a session the hub no longer
  knows), instead of retrying for the life of the process; a reconnect that times out or loses its
  connection still retries.
- Korean or other multi-byte text could reach the OMP extension with U+FFFD in it when a character
  was split between two socket reads. The extension now decodes across reads.

#### Delivery and relays

- The hub no longer stops with "store: database is locked" when something else touches its
  database for a moment: its own readers, a checkpoint, or you reading it with `sqlite3`. It
  waits up to 5 seconds for the lock, as SQLite expects; a lock held longer still stops it.
- Stopping the hub no longer starts new Discord, Telegram or Slack posts. A post already under
  way finishes, and the rest of an answer goes out after the next start, instead of being cut off
  by the exit and left "may already be posted".
- A background job's result that arrived after the lead's answer was posted could be lost when the
  lead's turn for it was still being written. Cataly now waits for that turn and posts the result
  after the answer, also after a restart.
- A message to a busy lead or lane (a long tool call, a subagent, a dialog) is no longer in doubt
  after 30 s. While the session works the delivery waits; the 30 s count once it is idle, and a
  session busy for 6 hours without the entry still ends in doubt. Lanes check an unconfirmed
  message every 5 s, as the lead does; idle lanes are not polled.
- A message in doubt no longer holds its Discord, Telegram or Slack room. The room's next messages
  go on, and the lead is told once which message it was (with its text when the transcript could
  not be searched). Rooms held that way are released when the hub starts. A hand-off that
  definitely failed (two lanes claim the thread, the lane is closing, the message changed) still
  holds the room, and `release` gives up only such hand-offs.
- A message in doubt is now written once more, under the same ID into the same conversation,
  before it is given up: it may arrive twice, but is no longer lost. A write OMP never answered is
  checked the same way. The resend is recorded first, so a hub stop never sends it a third time.
- Two inbox flushes at once (a turn end and a new message) could both write or resend the same
  messages. A lane's inbox now takes one flush at a time, as the lead's does.
- An inbox could get stuck retrying a batch over 256 KiB. Batches now count their envelope in that
  limit, and an older oversized message fails alone instead of blocking later ones.
- Relay answers are no longer lost when more than 8 MiB of transcript follows their request. The
  reader searches beyond the tail and remembers where it looked.
- Relay answers and later turns are masked for credential-shaped strings before they are stored,
  so retries stay masked too.
- Owner messages with no answer on Telegram and Slack now get the reminder and keep the lead from
  stopping or sleeping, as on Discord; the reminder names the message's relay.
- Telegram or Slack intake restarts (a config change, `release`, `reset`) left the old poller or
  socket running: Telegram got two long polls and Slack kept admitting senders removed from
  `allow`. The old source is now stopped first. Slack finishes an envelope it already read and
  gives its acknowledgement up to 500 ms before closing a stalled connection.
- Telegram could lose an owner message when its arrival queue was full or a store write failed. It
  now stops that batch, keeps the offset and retries after a minute.
- Slack no longer acknowledges messages it could not queue (queue full, write failed, admission
  timed out), so Slack redelivers them. An older redelivery is still admitted; a message already
  handed off is not admitted twice; a hand-off given up by a room release is not queued again.
- Slow Slack catch-up reads no longer delay Socket Mode acknowledgements. Live messages are queued
  durably meanwhile; a permanently unreadable room is held without delaying the others.
- Slack: a long answer to a request at the top of a channel, and the lead's later turns, now go
  into the request's thread instead of partly at the channel's top level.

#### Discord

- Discord could skip your message after a restart, reconnect or queue overflow when a newer message
  from someone else or a bot arrived during catch-up. Ignored live messages no longer move the
  room's read position until its history has been read, overflowed rooms recover even if the
  thread leaves the active list, and your newer messages wait for history.
- An open confirmation or choice question no longer swallows an ordinary message: a plain message
  (not a reply to the card) that does not answer it reaches the lead as a new request. A plain valid
  answer (`1`, `yes`, a choice label, or free text where allowed) still answers, and a reply to the
  card that does not parse still gets a correction.
- Form options with an explicit empty value keep that value instead of sending their label to OMP.
- Disabled select options are left out of form choices, defaults and answers; OMP refused them.
- A form with an optional radio group or select left unanswered was refused and posted again. The
  unselected field is now left out of the answer, as OMP does.
- Questions could show credential-shaped strings in their text and choice labels. They are now
  masked, including waiting notices, approval reasons and details, the approval card's command
  block and closing edits; answers and the command that runs keep the original values.
- With an interactions endpoint URL set, remote approvals posted without working buttons and waited
  forever. They are now denied before posting; ordinary questions still accept text replies.
- A question could still take its recommended answer on the old timer after intake restarted.
  Removing the card or ending intake now cancels the timer; a restarted intake uses the new time.
- The ops panel is redesigned as a Discord Components V2 message (#312, @tknmaxxer). The banner
  sits at the top of a container whose accent colour shows the state, under a large headline such
  as "🟢 All fine"; when it is not green, the reasons follow on the line below. Host, lead and
  lanes, usage, jobs and recent events each get their own titled part between dividers, the usage
  details button sits next to the usage, Refresh is the highlighted button, the unmute button is
  green while alerts are muted, and the version moves to a small last line. The usage details
  reply uses the same layout. Alerts stay embeds.

#### Lanes

- A lane thread made from your message in a watched thread asked Discord for a thread inside a
  thread, which Discord refuses. The new thread now sits beside it in the thread's watched parent:
  a forum or media channel gets a post whose first message is the title, an announcement channel
  an announcement thread, and a forum that requires a tag on every post is refused before anything
  is sent.
- Closing a lane could remove a worktree another open lane on the same machine used. It is now kept
  when another lane works or has registered a path inside it (symlinks resolved), and the close
  receipt names that lane. Concurrent registration is checked and stored before it reports success.
- A lane closing on a thread another open lane still uses now leaves the thread alone; it used to
  rename it `[done]` and could archive it. The last lane on the thread marks it done.
- A lane open busy setting up (a `git worktree add`, or preparing a worktree on a worker) held up
  every other lane's open. Opens now run side by side; only removing a worktree waits for them.
- A lane could cite a build or test OMP had moved to the background after 60 s, and the
  still-running call counted as evidence. It is now refused until OMP reports the job finished;
  a finished job counts with its final result, and a failed or cancelled one stays refused.
- Repeating a recorded lane step could fail when its evidence file was gone. Identical steps now
  return unchanged. A step with new evidence starts a new progress round, so a lane moving on only
  through steps is reminded and alerted again when it stalls.
- Retrying a steering message with the same caller ID no longer steers twice; the same ID with
  other text is refused. The receipt is stored before sending, so a crash blocks further messages
  until released, and release never resends the original.
- A lane's pull-request policy check could pass after reading only the first 100 commits or files.
  It now reads every page within one 120-second deadline, refuses incomplete lists, and refuses
  pull requests with over 3,000 files or over 250 commits (GitHub lists only the first 250).
- A slot waiter started without `--timeout` waits until granted or cancelled. It gave up after an
  hour with no change in its queue place, so a heavy job held for over an hour failed every
  command queued behind it.
- A slot request granted while the hub was still writing its queue place now runs at once instead
  of waiting for some other slot event or its timeout. A request for a free slot could hit this.
- macOS: free memory and load are read from the kernel instead of running `sysctl`, which could
  miss its two-second limit on a busy Mac and hold lane starts.

#### Jobs

- Stream jobs: output without line ends (a `\r` progress bar, binary data) no longer grows the
  hub's memory. Past 64 KiB the line goes to its private file as it arrives (at most its first
  4 MiB), synced before the event reports it saved. CRLF endings do not count and are not saved.
- A backup interrupted after committing could leave that commit local forever. An unchanged tick
  now pushes commits missing from the configured backup remote and branch, without needing a
  branch upstream; a missing remote-tracking ref also triggers a push, and a repository with no
  commit is left alone.
- Cron and one-shot command jobs could run 60 s or more late after waiting for a command slot.
  They now recheck the time after the wait and count the run as skipped; a skipped one-shot stays
  consumed and on hold. Manual dry runs still wait and run fully.
- More than 256 job-event destinations at once could leave the rest waiting for another event. The
  router now drains every page, keeping its concurrency limit, and a restart keeps queued ones.
- Large event bodies could make `events` fail with "bad reply". Pages now fit the control-socket
  limit, keep the newest events, and print an `--after` cursor for the rest.
- Owner regular expressions and stream filters accept common patterns such as `\d+`, `\w` and
  `(?i)secret`; the reduced regex build rejected them.
- Each owner-job tick saves its events, state and next run time in one commit. A crash before it
  rechecks the job; a crash after it keeps the saved next run time.
- GitHub checks no longer fetch a PR again when it was closed and still is in this check's list.
  Reopened PRs and open PRs outside the list are still checked.

#### Workers

- Adding a worker at an IPv6 address no longer fails when saving its config; the brackets are kept
  for validation and SSH.
- Removing a worker keeps the SSH host-key pin while another worker uses the same host and port
  (any letter case); the last one's removal drops every case variant. Enrolling replaces case
  variants instead of adding duplicates.
- Cancelling a worker request no longer keeps its SSH connection busy forever. A cancelled lane
  start closes its unclaimed OMP channel, even one that arrives later.
- A worker lane's report or step with `files` read them on the hub: a file only on the worker was
  missing, and a hub file at the same path was recorded instead. They are now read on the worker
  (at most 8 MiB each).
- After a worker reconnect, an earlier OMP that ended just as the hub asked about it could be
  reported as unknown ("No such process"), which held its lane. It is now reported as ended, so the
  hub reconciles it. The hub's own lead recovery uses the same check.

#### Voice

- Voice builds use curve25519-dalek 5.1.0 for str0m's DTLS keys (RUSTSEC-2026-0620). The 4.1.3
  copy under DAVE's MLS stays, because its faulty AVX-512 code exists only on nightly compilers.
- Switching voice to a Discord channel created while the hub runs no longer fails with "not a guild
  voice channel"; the channel cache follows creations, updates and deletions.
- Voice setup no longer rejects a channel whose overwrites grant Connect or Speak when the bot's
  roles lack them; it checks the effective channel permissions first.
- `cataly update` or `rollback` during a call failed after 60 s while the call wound down (up to
  90 s). The update now waits for the call's bound plus a margin and says so once ("음성 통화를
  정리하는 중이에요 (최대 90초)"); past the bound it holds with nothing changed and says why.

#### Setup and install

- Setup can update settings under a table header with a trailing comment, such as `[lead] # main`,
  without adding a duplicate table; the header and comment are kept.
- `cataly setup` no longer resets a `[destinations.cataly-ops]` you pointed elsewhere to
  `#cataly-ops`, and no longer creates that channel when the destination is set.
- The user service keeps absolute `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_DATA_HOME` from the
  shell when enabled or refreshed, and OMP child processes follow them. The Linux unit carries
  `XDG_CONFIG_HOME`, but the shell and the systemd user manager must agree on it to find the unit.
  Service commands refuse non-UTF-8 XDG homes rather than silently using defaults.
- `cataly update` and `cataly rollback` speak `[hub] language`: the result, the held,
  switched-back and needs-attention outcomes (`보류:`, `되돌림:`, `확인 필요:`), the busy wait naming
  the busy session, and every refusal you act on. Developer errors stay as said, inside those
  sentences. Their `--help` follows `[hub] language` when a config is readable; other help stays
  English.
- OMP 19.3.0 added a `gitlab` tool that Cataly did not know, so Cataly's checks against the newest
  OMP failed. It is now known as an optional tool like `github`: off unless you turn it on in OMP.

### Performance

Measured on Linux x64 (16 cores); figures and commands in `docs/measurements.md`.

- Smaller binaries, built with whole-program optimization (fat LTO) and the regular-expression
  engine without its optional speed-ups: default 17,589,624 → 16,918,648 bytes (−3.8 %), voice
  27,550,456 → 25,938,808 bytes (−5.8 %), stripped, Linux x64. Patterns match as before; a
  stream filter takes a few microseconds a line instead of tens of nanoseconds (0.4 % of one core
  at 1,000 lines a second).
- A message to a busy lead or lane is confirmed 0.1–0.7 s after OMP shows it, instead of at the end
  of the turn: with 4-second turns, p50 3,532 ms → 124–133 ms. The hub looks again 100, 300 and
  700 ms after OMP announces the message, and a second message no longer waits behind the first.
- The database gives back WAL disk space after a checkpoint, keeping at most 1 MiB: retained WAL
  5.8 MB → 1.0 MB. Commit durability (`synchronous=FULL`) is unchanged.
- Fewer copies on the busy paths: OMP replies are handed over instead of copied (a 100 KB reply
  183 µs → 0.5 µs, 3,005 → 0 allocations), a Discord, Telegram or Slack request is no longer
  copied for each retry, a reply's body and headers are kept as received, and an event reaches
  the lead router and `cataly events --follow` without a copy for each of them.
- Voice stays on but no longer wakes its audio loop every 20 ms while waiting for a call: idle
  context switches 109 → 52 a second. Call audio and the end-of-call summary keep their timing.
- GitHub checks: 7 → 1 `gh` calls per tick with six closed PRs.
- Owner jobs: 17 → 8 store commits over eight ticks.
- The ops panel no longer edits its Discord message every minute for moving numbers (load, free
  memory or disk, a usage share): 59 → 4 edits an hour. A real change (a state, a reason, the
  colour, a count, a job, a recent event) or 🔄 still updates it within a minute; moving numbers
  catch up at least every 15 minutes.
- A `cataly config reload` (or SIGHUP) that sets up or moves the ops room posts the panel at once
  instead of within 30 s; other panel changes from a reload show right away too.
- CI now fails when a release binary (with or without voice) or the idle hub's memory grows past
  its limit for the platform; it used to print the figures only. New tests keep Telegram and Slack
  off, with no calls, until their owner is set, and keep a real 0.2.6 config passing
  `cataly config check`.

## 0.2.8 (2026-11-28)

- The upgrade to 0.2.7 could hold the lead as "ambiguous lead binding history" when its working
  directory had changed at some point, leaving only `lead start --fresh`, which abandons the
  conversation. 0.2.8 resumes the newest conversation, and a store already held that way is repaired
  at start (schema 13, additive; the reader floor stays 11).

## 0.2.7 (2026-11-28)

### Upgrade notes

- **Worker update required:** protocol 2 refuses protocol-1 workers. Run `cataly update` on each
  worker PC; until then its lanes are held, with their conversation and work retained.
- Conversation-safe stores require schema reader 11. Older hubs must not open them and bypass
  the resume anchor; retain the new version, or explicitly restore the pre-upgrade store backup
  before a compatible downgrade. The store moves to schema 12: `0011_lead_anchor` (raises the
  reader floor to 11) and `0012_outbox_turns` (additive: a later turn's parts, the floor stays 11).
- **Going back a version can no longer strand the hub.** `cataly version --json` reports
  `store_reader`, the newest store schema the binary reads. `cataly rollback`, an update or install
  that switches versions, and `install.sh` over an existing install (through the installed binary's
  new `cataly install --preflight <binary>`) read the store's `meta.min_reader` read-only and refuse
  a version that cannot open it, before the hub is stopped or any file switched (exit status 6). A
  version without the field uses an exact released-version table: 0.2.0–0.2.5 read schema 9;
  0.2.6 reads schema 10. Unlisted versions fail closed. The message, in `[hub] language`, says the store was upgraded for conversation
  safety and which version cannot read it, and offers staying on the current version or restoring
  the store copy the hub made before that upgrade (named when one exists; updates keep none of their
  own). An `install.sh` or binary already published cannot be taught this check: going back with one
  of them leaves the older hub refusing to open the store, with nothing lost; installing the current
  version again brings it back.
  An unreadable candidate report also refuses an install over retained state; an empty home
  remains installable without a store-reader capability.
  Preflight uses a query-only reader with a 250 ms busy limit; an unreadable floor refuses
  rather than waiting on or changing a running hub's store.
- Automatic update switch-back refuses an old reader after the new hub migrated the store beyond
  its support, leaving the new version selected with an owner-attention explanation.
- After an update, sessions still recovering are reported as recovering, not as a final state,
  by the hub's message and by `cataly update`; a second `update.sessions` message gives the final
  result once they settle.

### Lead resume and startup

- Retain the lead's proven conversation independently of failed launch attempts and history
  retention. Pins select their exact earlier binding; missing, unsafe or unverified transcripts
  hold rather than silently starting fresh. After a failed explicit fresh start, use
  `lead start --fresh` to retry fresh or `lead start` to resume the retained old conversation.
- Bound headless startup from spawn through exact binding by one 60-second deadline, with a
  15-second notice, verified process cleanup, and a durable 300-second recovery episode.
  Retain pre-binding ownership evidence across hub crashes; input stays fenced until the
  validated identity is committed.
  Duplicate same-target starts leave the owned attempt running; a refused busy stop leaves
  recovery intact. Worker termination receipts must match the exact persisted attempt token.
- Recover the lead on its existing session after a transient rpc-ui ready timeout. Retries use the
  lead's existing backoff after verifying the child exited and the session lease is free. Failed
  resume attempts keep their diagnostics without superseding the last bound session
  ([PR #299](https://github.com/vntrevx/Cataly/pull/299), @Momentum96).
- Explicit fresh intent clears a migrated anchor hold. Ordinary A-to-B conversation histories
  resume their newest proven binding, and an owner retry of a first failed start needs no
  `--fresh` when no conversation ever bound. A 0.2.6 binding recorded with a model-mismatch
  fault (as a suffixed model such as `x:high` left on every start) migrates as a binding with
  its model unverified; the model is checked again at the next start. A 0.2.6 start left
  `starting` by a crash, with no startup journal, is failed as 0.2.6 did, not held. Startup
  model mismatch keeps the process open and input fenced until `lead accept-model` durably
  commits the accepted identity; the fenced start ends its recovery episode, so a later exit
  gets a fresh retry window. A model fence also prevents idle sleep, so the session stays
  available for that decision.
- The owner hears directly, in `[hub] language`, when the lead is still starting at 15 s (once
  per recovery) and once per hold, with the reason, what is kept, `cataly lead start` after the
  fix, and that an update does not lift the hold. A hold found again after a hub restart or an
  update is not announced again. `cataly lead status` and `cataly health` show the target, the
  startup phase and elapsed time, attempts and next retry, the last cleanup and lease evidence,
  the inbox counts, and the same hold text; the ops panel shows a recovering lead.
- **A lead woken from sleep or restarted after a crash no longer gets a second start recap.**
  The recap goes in front of a new conversation and of the lead's first connection after a hub
  start; the extension's hello on a resumed or woken session is a connection, not a new
  conversation, so it adds none.
- Tern startup journals retain the block ID and process birth identity; confirmed block close
  or disappearance of that exact process proves termination. Unknown exits remain held.
  A stopped Tern lead or lane is confirmed only once its OMP process is gone: OMP gets 5 s to exit
  after it shut down, then Tern closes the block, and the stop answers when that process has
  ended (5 s more at most; a process still running stays unconfirmed). Before, `lead stop`
  answered while OMP still ran, and a `lead start` right after it could find the session held.
  A hub stopped during a Tern start before the bridge's hello, with no process recorded yet,
  reconciles that attempt by a confirmed close of its recorded block, or Tern's answer that it
  has no such block, instead of holding the lead for good. The block ID is read from what Tern
  prints (`"block": 3`); before, it was never recorded with Tern 0.9.36, so neither this nor the
  block close at a stop could happen.
  Settled startup receipts are pruned only after no anchor, recovery episode or lane references
  them; current and uncertain attempts are never discarded merely because they are old.
  Maintenance collapses only superseded duplicate binding tuples, retaining the current anchor
  and latest evidence for every pinnable identity. A crash before receipt pruning leaves a
  harmless retained receipt that the next prune can remove.
- `lead start` right after `lead stop` is no longer refused with the stop's own reason ("stopped:
  clean") when the hub's supervisor was just checking the lead; only a start that actually ran
  meanwhile answers a waiting one.
- A written message is resent after a restart only when the whole transcript proves it absent.
  The marker search now covers the entire file instead of its newest 8 MiB, and a partial,
  unparsable, oversized or unreadable transcript (or a search out of time) leaves the message in
  doubt for the owner instead of writing it again. A resend still happens at most once, under
  the original delivery ID, into the same session; worker deliveries are never resent
  automatically. Protocol 2 workers answer the hub's search with `absent` or `unknown`.

### Model selectors

- **No more false "model mismatch" for thinking suffixes.** A configured model such as
  `anthropic/claude-opus-5-5:high` is checked against what OMP itself resolves it to: the base
  model at that thinking level. The hub asks the session's bridge with a read-only query within
  the startup deadline; an ID with a colon part of its own (`ollama/qwen:14b`) stays whole, and a
  level OMP clamped is still a mismatch. The lead, lanes, the lane model barrier, `lead model`,
  `lane model` and terminal sessions all use the resolution; neither a terminal `lead model` nor
  `lane model` splits the selector at its first colon, and `lane model x:high` keeps its level
  for the lane's next start. The lane model barrier moves to a new model only once the change is
  confirmed; a refused change leaves the old model flowing. A bridge older than the hub cannot
  answer: the session stays open and fenced
  as "model unverified" at once. A session whose extension never connects is not a failed start
  either: at the end of the startup deadline it binds, fenced the same way. The owner hears once
  (not on every restart) to run `cataly update` or restart the session, or to keep the model with
  `cataly lead accept-model`.

### Lanes

- Failed lane resumes (hub restart, worker reconnect and explicit reopen) keep the exact session,
  run, mailbox and worktree ownership, held with diagnostics rather than rolling back prior work.
  Fresh launch rollback is limited to the attempt's own proven unused allocation.
- Worktree removal now requires a durable close/rollback intent, confirmed writer exit and a fresh
  preservation check. Tracked, untracked and ignored files, unpushed commits, uncertain input,
  published files and unknown checks all keep the worktree; removal failures retain the record
  and appear in its receipt. Remote EOF is not a worker reap acknowledgement. Ignored cache
  disposal is a separate explicit owner action, not part of close or recovery.
- Reopen answers with `resumed`, `recovering` or `held` after its first definite outcome instead
  of blocking the caller for the whole recovery episode. Continuing recovery retains ownership,
  reports its final result to the owner and lane thread, and is cancelled by close, park or hub stop.
- `cataly lane status <key>` shows the named lane. Lane alerts and recovery recaps reach the
  owner's home room directly, even while no lead is available.
- Legacy lanes without startup journals may resume only with their saved identity, no recorded
  attempt ownership and a fresh free-lease check. Recorded unknown ownership still holds.
- Explicit reopen records its recovery episode, run, note and completed step durably. A hub stop
  cancels the live attempt; restart continues that same intent without repeating its run or note.
  Owner-paused or held lanes without a reopen intent stay down. Failed reopen preflight changes
  nothing, and holding an already-held lane preserves the first reason.
- In-doubt input prevents destructive worktree removal, not a safe park or close. The message
  ledger and kept worktree remain available for inspection; uncertain input is never replayed.
- Your answer in a headless lane's thread now reaches a lane that paused its own goal while
  waiting for you. An owner or lead message resumes that goal before delivery only when the
  lane is not owner-held, reopening or in doubt. Reminders and budget blocks never resume it.
  Tern cannot prove who paused its goal, so it stays paused and reports how to continue explicitly
  in the terminal or with `lane.pause` followed by `lane.resume`; no automatic answer-resume
  ([PR #311](https://github.com/vntrevx/Cataly/pull/311), @tknmaxxer).
- A delivery set aside now records the check that refused it (`not ready: the goal is paused`)
  instead of only the session status. While a paused or budget-blocked goal still keeps your or
  the lead's messages out, the lead gets one `messages undelivered` alert naming the reason.
- A terminal (Tern) lane keeps its `cataly_lane` tool when the hub sets its goal right after the
  lane connects. Stock OMP's goal mode reads the enabled tools before it switches and sets them
  after, so a goal entered while the extension was still activating its tool dropped it, and the
  lane could not report. The extension now finishes activating its tools before it runs any hub
  command.
- The lead's answer no longer lands in a lane's new thread before the kickoff when it is ready
  while `lane.open` is still making that thread from your message (on a worker, during the push).
  The thread is the lane's from the moment its creation is recorded, not only once the lane's
  record is saved, so the answer stays in the channel as the lead's pointer.

### Answers and messages

- A background job that finishes while the lead answers you no longer replaces the answer. The
  answer is the lead's final message of the turn your message started; a turn OMP starts by itself
  afterwards, as for the job's result, never takes its place, so the real answer is the reply again
  instead of a one-line "the backup finished". That later turn's text is still posted, after the
  answer and where the answer went (the channel or its thread), as its own message that replies to
  nothing and settles nothing. It is stored before it is posted, like the answer, and a restart
  finds it. Discord, Telegram and Slack alike. An older version posts such stored text like the
  rest of an answer ([PR #313](https://github.com/vntrevx/Cataly/pull/313)).
- A lead with `[lead] idle_sleep` no longer sleeps through the reminders for a message of yours it
  has not answered: while such a message still has a reminder to come (1, 4 and 16 minutes after
  it arrived), the lead stays awake. Once the message is answered or no reminder is left, it may
  sleep as before (from #290, @betive37).
- The 👀 on your message shows while the lead works on it; once the answer is posted a done mark
  replaces it: ✅ on Discord (also when the answer went into a thread), `white_check_mark` on
  Slack, and 👌 on Telegram, as ✅ is not a reaction Telegram lets bots set. The done mark is added
  before the 👀 is removed, so your message never shows neither. An answer in doubt, given up or
  not delivered keeps the 👀. The swap comes after the answer and never holds it up, once per
  message: a restart right after the answer finishes it then, never twice, and a failed step is
  logged once and not tried again. A later turn's text still to follow the answer (a background
  job's result) never holds the done mark up.
- Cataly addresses the owner as "주인님" in Korean and "Master" in English instead of "보스",
  "주인" and "boss"/"the owner": the update notice and message, the closing line of an approval
  card ("주인님이 허용했습니다"), a typed answer ("주인님이 채팅으로 답했습니다") or an answered
  question ("Answered by Master: …"), the refusals of other people's presses ("이 버튼은 주인님만
  누를 수 있어요."), and the lead's and lanes' guidance.

### Hosted-tool policy

- One hosted-tool policy hides and denies `eval` and its unavailable helper instructions, keeps
  debug/LSP offered, and reports trusted owner-installed MCP/extension tools at startup. Stock-OMP
  contracts gate PRs and releases against both the minimum and latest versions; the documented shell
  and reset guards prevent accidents, not arbitrary spending. Thanks to @Momentum96 in
  [PR #300](https://github.com/vntrevx/Cataly/pull/300) for finding the eval mismatch.
- Every hosted OMP launch now sets `PI_PY=0` and `PI_JS=0` last. Stock OMP refills unset or empty
  variables from project, agent and home `.env` files, so a `.env` line could turn the eval
  kernels back on. The variables come from a table derived from OMP's settings schema, and a stock
  contract fails when OMP adds or renames a binding for a pinned setting.
- The OMP probe keeps reading OMP's output until OMP exits. With an MCP server configured, stock
  OMP 19.1.1 could still write after the probe's last request and then exit with an error on the
  closed pipe, so the probe failed and the lead never started.

### Ops panel

- The ops panel names why it is not green after its summary, the most serious first
  (`🔴 확인이 필요해요: 디스크 여유 3 GB`, `🟡 Worth a look: anthropic limit 100%`). The host
  line names the alert's cause ("과부하"/"overloaded" for load only, "메모리 부족"/"low memory",
  "디스크 부족"/"low disk"), and so do the alert post and its recent line: a low disk at 20 % load
  showed as "과부하" and "서버 부하가 5분 넘게 높아요". `pressure.alert` carries a `cause` field.
  A cause that has passed shows as recovering until the pressure job's next tick clears the
  alert, and the load margin now applies only once the load itself was over the line. A lead
  restarting on its kept conversation is named too ("리드 복구 중"/"lead recovering").
- The ops panel's pictures are sharper: the banner is 1024×341 and the thumbnail (also on job
  notifications) 512×512, cut from the same originals with the same framing, instead of 768×256
  and 160×160 at heavy compression.
- A channel dropped with the Watched channels picker is out from the moment the picker answers.
  Before, a message sent there within the next moment, while the running intake had yet to follow
  the new list, could still reach the lead and be answered.
- A hub stopped during a voice call waits for the call to finish its accounting before it exits.
  Before, a ledger write cut off by the exit held voice ("ledger write failed: … was cancelled"),
  so voice stayed off after the restart or update until `cataly voice restart`.

## 0.2.6 (2026-11-27)

- The npm/Bun `cataly` launcher now takes signals before it starts the binary. On a busy machine a
  stop signal sent right after the start (as a service manager or a terminal's Ctrl-C may do) could
  end the launcher by default, leaving the binary running without its parent (#297, @betive37).
- The lead can create the owner notes with `profile.create` when the owner asks for them. The op
  takes the owner's message and is refused without one; the message becomes the first change-log
  line of the new file. The notes check refuses email or token-shaped citations before any file
  is created. Creating them twice is still refused (#295, @tknmaxxer).
  Before, `profile.save` refused until the owner ran `cataly lane profile-create` in a terminal,
  even after asking the lead to make them.
- The lead's `question.ask` posts in the Discord thread it names (`thread: "discord:<id>"`) when
  no `room` is given, instead of the home channel. A `room` that is not a Discord channel ID is
  refused instead of silently posting in the home channel, and so is a definitely rejected post.
  An uncertain post stays in the ledger and is reported as in doubt, never as a reason to post
  again. The owner's reply to the lead's open question goes to the lead even in a thread an open
  lane owns (#281, @betive37).
- A question the lead records (`cataly_lead` op `question.ask`) now has one button per option
  on Discord, labelled with its number; the recommended one is highlighted but never chosen by
  itself. Your press answers the question exactly like a reply with that number: the ledger
  records it and the lead is told which question and option (event `question.answered`). Anyone
  else's press, and a press on a question already answered or withdrawn, gets a private refusal.
  However the question is settled (button, reply, or the lead's `question.answer`, `choose` or
  `withdraw`), its message then says so and loses its buttons. Replying with a number or free
  text works as before. Buttons come only when presses reach Cataly over the Gateway (the same
  condition as for OMP's questions); otherwise the question is text only, as before (#292, @betive37).
- The Watched channels picker accepts readable channels again: its single bounded permission
  check now requests two archived threads, Discord's minimum, instead of one (which Discord
  rejects with HTTP 400 / error 50035). The fake Discord enforces archived-thread limits of
  2–100 and message-history limits of 1–100 so invalid page sizes fail in CI.
- Discord voice now joins when you enter the configured voice channel and leaves when you leave,
  including after hub starts, updates and voice restarts. Silence closes only the paid session
  while you remain; status and the ops panel distinguish waiting for you, in the call and held.
- Answers go into owner-started Discord threads and lead work threads outside lanes, with typing
  in the same destination. Lane-owned threads keep the kickoff first and the lead's pointer in the
  channel. Each part's destination and uncertainty are durable before posting: restart resumes at
  the current destination, and an uncertain part never moves even when its thread closes. Only a
  definite refusal permits fallback, with a continuation note for a partially moved answer
  (#284, @betive37).

## 0.2.5 (2026-11-27)

- The lead can open lanes again: `cataly_lead` now declares every parameter its operations read,
  with its real JSON type, so a model that follows the schema sends `checks` as a list of signal
  objects, `worktree` as `{path, branch, base}`, `ceilings` as an object and the lane fields
  (`key`, `brief`, `brief_file`, `thread_from`, `kickoff`, `cwd`, `model`, `origin`, `look_only`,
  `worker`, `priority`, `after`, `expires_hours`, `preview`, `request_id`) typed. One table in
  `src/params.rs` builds both tools' schemas and every operation reads its input through it, so the
  schema cannot fall behind the operations; a test walks each tool's operations from its entry and
  fails on a parameter that is read but not declared, declared with another type, or offered and
  never read. Onboarding's consent and tool answer is now `reply`, because the lane dialog's
  `answer` is an object and one name cannot be two types. The bridge's facts about a report's calls
  travel under `facts`, so they no longer overwrite a step's `evidence`.
- **Remote workers, phase 1 (enrolment and connection).** `cataly worker add user@host[:port]`
  makes one ed25519 key for that machine and prints the `cataly worker init --hub-key '…'` line
  to run there. `worker init` writes a `restrict,command="… cataly worker serve --hub <id>"` line
  into the worker's `~/.ssh/authorized_keys` (with `from=` when given), checks `omp`, `git` and the
  bridge link, says plainly that lanes run tools with that user's rights, and prints the host-key
  fingerprint. `worker add … --host-key SHA256:…` pins that key in Cataly's own `known_hosts`,
  connects with `ssh -F none` (no agent, no forwarding, no config file, no ProxyJump), refuses a
  worker where the forced command did not apply (the marker command `cataly-worker-v1` ran), and
  writes `[workers.<name>]` through the shared config writer. `--tailscale` resolves the machine
  with `tailscale ip` and refuses addresses off the tailnet. `worker list`, `worker doctor` and
  `worker remove` ask the hub; `cataly status` and the ops panel show each worker's state. A
  worker with another worker or bridge protocol is refused as incompatible, naming
  `cataly update` on that machine.
- **Remote workers, phase 2 (lanes on workers).** `lane.open` takes `worker` (a configured
  name) and the lane record keeps it; `lane.workers` lists each worker's platform, state, lanes in
  use and repositories. The lead sets `worker` only from evidence: the owner names the machine or
  a platform only it has, or the repository's origin is listed for that worker; never by default.
  The worker keeps its own bare clone per Git origin under its root (never a folder of its user),
  fetches, checks that the commit is on the origin ("push it first, or open the lane here") and
  adds a worktree per lane at that commit. Uncommitted edits of the hub checkout stay behind; the
  open's reply and the thread's kickoff line say where the lane runs, at which commit, and that.
  The worker's own OMP runs the session over the worker stream (no hub credentials, its own
  logins), its session file stays on the worker, and delivery and resume checks of that file run
  there with the hub's parsers. `command` and `file` checks run on the worker, `pr_merged`,
  `issue_closed`, `web` and `pr_policy` on the hub; a worker lane's receipt names where each ran.
  Bridge connections travel as channels of the worker stream and are accepted only for lanes on
  that worker: never the lead, never another worker's lane, never the control protocol. A lane
  whose worker drops is lost; its OMP ends there, and the lane comes back by itself on the same
  session file through the hub-restart path once the worker answers. A message the drop left
  unconfirmed is then found in that file or ends in doubt: never resent (a local lane's message
  whose process ended is resent once; a worker's process ends out of the hub's sight), the lane's
  `lane.send` fenced until the lead releases it, and the lead and the owner told once. A lane for
  an offline worker is queued and starts by itself once the worker is reachable. The ops panel's
  worker line shows each worker online, idle, offline, reconnecting (lost lanes wait for it),
  refused or incompatible, with its lanes in use. Remote lanes are headless only and count toward
  `[lanes] max` and the worker's `lanes`, not toward `[sessions] cap`; their spend is not read on
  the hub yet.
- A lane message that ends in doubt after it was written (no session-file entry within 30 s, or
  an unanswered write) now fences the lane and tells the lead and the owner; before, only the
  delivery record said so.
- One base64 encoder and decoder (`sys::base64`) replaces the two copies.
- A Telegram, Slack or Discord message read live is no longer handed to the lead by a round that
  finds it queued before its arrival finished. Such a hand-off lost the message's wake from
  `cataly stats` (`*_wake_latency`) and left its read time in the hub's memory for good. The
  round now waits for the arrival, and no read time outlives its message, also when the message
  leaves the queue without a hand-off (a reset, a channel leaving scope).

## 0.2.4 (2026-11-27)

- The ops panel has a **📡 Watched channels** button. It opens a private Discord channel picker
  with the watched channels already chosen. On submit the hub checks that the bot may view and
  read the history of each newly picked channel (one call each) and refuses the whole pick,
  naming the channel and the missing permission, if not. Then it writes `[discord] channels`
  into the config file as it is at that moment (keeping your other lines, moving `home` to a
  watched channel when needed, dropping unwatched channels from `others`), checks it as
  `cataly config check` does and applies it as `cataly config reload` does. Only
  `[discord] owner` may use it, from `[discord] guild`; an invalid result or a failed write
  changes nothing. Channels past the picker's 25 are kept.
- A change of `[discord] channels`, `home` or `others` alone, from the panel or
  `cataly config reload`, now applies on the running Gateway connection: a new channel is read
  from the moment the change was applied and catch-up after a reconnect covers it; a dropped one
  stops being read at once. Before, any `[discord]` change restarted intake and opened a new
  connection.
- A watched channel the bot cannot read no longer stops Discord intake for every channel: it
  leaves intake alone with one `relay.held` notice naming the missing permission, at start, on a
  channel change or when a catch-up read meets it.
- The lead sleeps when it has been fully idle for `[lead] idle_sleep` (default `2h`; `0s` turns it
  off): no turn, no message waiting or in doubt, no open card or owner question and no open lane
  (quiet notes wait through the sleep and go with the first turn after it). The hub
  stops its OMP the orderly way and keeps the session; an owner message (typed or spoken), an
  urgent event, a lane report or `cataly lead send` resumes the same session, and the message is
  delivered once it is accepted. `cataly status`, `cataly lead status`, `cataly health` and the
  ops panel show `asleep`; an update keeps a sleeping lead asleep.
- The lead hands work to lanes. It does work likely to take 5 minutes or less itself in the
  channel; longer work, development in a repository and work worth running beside other work go
  to a lane in a thread under the owner's message, with a brief, done checks and a one-line
  kickoff (`lane.open` `kickoff`, posted first in the new thread), and the lead answers with one
  line naming the thread. An owner message in a lane's thread that asks to split a task out
  becomes a second lane in a new thread beside the first (Discord nests no threads, so
  `thread_from` a message inside a lane thread starts the thread in its channel).
- A lane opened with `worktree` now works in that worktree. Before, its session, its done checks
  and its brief's directory were the repository it was cut from, so lanes meant to edit in
  parallel all edited the main checkout.
- `cataly setup --voice on` turns on Discord voice calls in one command. It fills in every
  `[voice]` key the config does not set yet: a voice channel (`--voice-channel <id|name>`, else
  the server's only one, else `General`/`일반`, else a `Cataly` voice channel found or created),
  the lead's home channel for the text, the models, voice and prices the live voice test uses, the
  system time zone, the caps (30 minutes and 3 USD a day unless `--voice-daily-minutes` or
  `--voice-cap-usd` say otherwise) and the key file (`--voice-key-file`, else
  `secrets/voice-key`; without one setup stops before enabling anything). Keys you set are kept.
  The summary says that calls cost money on your OpenAI key and shows the caps. `--voice off` turns
  voice off and keeps the other keys. `cataly config check` now warns when voice is enabled but
  would stay off, and names why. Before enabling voice, setup checks that the bot may view, connect
  and speak in the voice channel; if not, it stops and prints a fresh invite link or names the
  channel overwrite to fix.
- The bot's invite link now also asks for Connect and Speak, which voice calls need
  (`permissions=2252126234414160`). A bot invited before keeps its old role until you open the new
  link.
- Usage no longer holds session starts. The `quota` job keeps its alerts (one warning per level,
  `levels` default `[70, 85, 95]`, and one note when a limit falls back below every level), and
  the ops panel keeps its usage bars and turns amber at 90 % for a provider a live session uses.
  `cataly quota`, `cataly quota lift`, the `quota.hold` and `quota.released` events and the
  held-lead lines of `cataly lead status`, the panel and the update message are gone; `cataly
  limits` shows usage. `alerts.quota` now posts a usage alert (`quota.level`).
- A quota job's `hold` setting no longer does anything. The hub removes its line at start, keeps
  the file as it was in `config.toml.before-0.2.4` and records a `config.cleaned` event; a file it
  cannot write keeps the line, ignored, and `cataly health` and `cataly config check` name it.
- An owner job's one-off server or network failure (HTTP 5xx, 429, a timeout) is retried on the
  next tick and becomes a `job.failed` event, and so a note for the lead, only when it happens
  twice in a row; a 404, 401 or bad setting is reported at once as before.
- The planner no longer logs "planner pass failed" when it skips a pass that is not due yet.
- On macOS the CLI now reports a control connection the hub closed without an answer as "the hub
  closed the connection", as on Linux, instead of "Invalid argument (os error 22)". macOS can
  report such a close as EINVAL or ENOTCONN rather than end of stream; these, like EPIPE and
  ECONNRESET, count as closed without an answer on every platform, so `cataly update` and
  `cataly rollback` count the stop once the hub has ended.
- An OMP that is slow to exit after end of input on a loaded host no longer fails the OMP probe
  when it ends at TERM; only a failed exit or one that needs KILL does. At hub shutdown each lane
  now gets the same 27 s as the lead, so a slow exit keeps its full TERM grace before any KILL.
- Voice no longer fails and holds itself right after a pass to the lead with "provider error
  unknown_parameter: Unknown parameter: 'delegation_id'". Continuing the backend after a tool
  result sent `delegation_id` on `response.create`, which takes only `type` and `event_id`. The
  fake realtime server in the tests now rejects every field the Live API does not document for an
  event, with the API's error shape.
- Lead replies are now spoken in a live call, and a quiet call closes after the idle time. The
  provider streams output audio all the time, silence included, and every chunk counted as
  output, so voice never saw a pause: no reply piece was offered and idle close never came. Only
  audible audio (at or above -55 dBFS) now counts as output.
- After a provider failure or a voice cap, the summary post says what the owner and the
  assistant said and what the tools did, instead of only "no summary: the session failed". No
  model call is made, and voice stays held until `cataly voice restart`.
- A quiet owner no longer logs "voice receive stalled; stream restarted" every 10 to 15 s. Discord
  sends no audio during silence and reports speaking once, so silence was taken for a stall; a
  stall is now owner audio that keeps arriving but does not decode.

## 0.2.3 (2026-11-27)

- `cataly update` and `cataly rollback` no longer report a stopping hub as held. A hub that
  accepts the orderly stop now writes its acceptance before it begins to stop; before, a hub
  that stopped quickly could close the connection first, and the update said "held: the hub did
  not stop ... nothing changed" while the hub ended and was not started again. A connection
  closed without an answer now counts as a stop only once the hub has ended within the minute,
  and the new hub is started only once the old one has released its lock.
- Installing or updating with `install.sh` no longer fails when Linux briefly refuses to start
  the staged binary for its version report ("Text file busy"); the start is retried for up to
  1 s.
- A lead in a Tern terminal no longer has a message put in doubt ("the bridge did not answer
  deliver within 10 s") when its session starts or compacts while a message is on its way. The
  hub handed the lead its recap on the bridge connection itself and read nothing more from it
  until then, so the bridge's answer waited behind a recap that waited for that answer. Seen on
  the first message after a start on slow Intel Macs.

## 0.2.2 (2026-11-26)

- The source and the releases now live together in vntrevx/Cataly.
- Releases for macOS and Linux on arm64 and x64: `linux-x64`, `linux-arm64`, `darwin-arm64`
  (Apple Silicon) and `darwin-x64` (Intel Macs). `install.sh`, `cataly update` and the npm and
  Bun packages (`cataly-<target>`) pick the binary for the host. Windows is not supported.
- On macOS, `cataly setup` makes a launchd agent (`~/Library/LaunchAgents/dev.cataly.hub.plist`)
  where Linux gets a systemd user unit.
- The store's bundled SQLite is 3.54 (rusqlite 0.41), past RUSTSEC-2026-0459.
- Cataly sends no telemetry. The opt-in usage counts and the `[usage]` config table are gone; a
  config that still has a `[usage]` table is refused, so delete it.

## 0.2.1 (2026-11-26)

- Cataly is now open source under AGPL-3.0-only, with commercial licences available from vntrevx;
  the source is public at https://github.com/vntrevx/cataly-core.
- The quota gate holds new sessions only, as documented. Resuming an existing session no longer
  waits for it: the lead's last session and parked or live lanes come back after a hub restart,
  `cataly update` or `cataly rollback`, and `cataly lead start` without `--fresh` resumes. A
  fresh lead (`lead start --fresh`, or a first lead with no session yet) and new lanes still wait.
- When the gate holds the lead, the hub says so: the `lead.refused` alert, `cataly lead start`,
  `cataly lead status`, the ops panel, the `cataly update` line and the update message (Korean
  and English) name the provider, the limits with their reset times and `cataly quota lift`.
- `cataly update` and the update message no longer wait out the full minute when the hub does
  not start the lead: a refused start is reported at once with its reason, and a hub that does
  not answer in time is reported instead of said nothing about.

## 0.2.0 (2026-11-26)

The first public release. Releases now come from `github.com/vntrevx/Cataly`, for Linux x64
(macOS arm64 follows once its build is published).

- Install with npm or Bun as well as `install.sh`: `npm install --global cataly` or
  `bun add --global cataly`. The package runs the same binary; the hub links its OMP extension
  when it starts, and `cataly setup` makes the user service as before.
- `cataly update` on an npm or Bun install updates through that package manager, with the same
  ordered stop, restart, wait and lead resume as an `install.sh` install; if the new version does
  not come up, the earlier one is installed again. The service it runs keeps working across
  upgrades. `cataly rollback` and `cataly uninstall` say which package-manager command to use.
- `install.sh`, `cataly update`, `cataly check` and the daily release notice take the newest
  stable Cataly release: prereleases, drafts and other software's releases in the repository are
  skipped, and a release without this host's files is refused with its name and what it lacks.
- Everything from 0.1.x carries over: one-command `cataly setup`, the lead and lanes resuming
  across updates and restarts, the `#cataly-ops` status panel and alerts, watch jobs, Discord,
  Telegram and Slack rooms, and Discord voice.

The 0.1.x entries below were internal builds of this product and were never published. The npm
packages `cataly@0.1.3` and `cataly@0.1.4` (2026-11-21) are the earlier, separate product, not
these versions.

## 0.1.5 (2026-11-26)

- A held provider that no live session uses no longer turns the ops panel amber, and its spent
  limit no longer counts as a high limit: with nothing else wrong the panel is green, with the
  held-provider line and the per-provider ⛔ marks still shown.
- A usage limit turns the panel amber only at 90 % or more, not 70 %. `[quota] levels` alerts
  are unchanged.

## 0.1.4 (2026-11-26)

- The ops panel, `cataly limits` and quota events name every provider as OMP reports it, an
  extension provider such as `devin` included, instead of "unknown".
- The panel's session count includes the lead, and the `max_sessions` check on a lane start now
  counts the lead too, so both use the same number.
- A held provider that no live session uses turns the panel amber, not red, and a line under the
  summary names the held providers and says sessions on other providers start normally. The
  panel turns red when a live session's provider is held or the lead is held.
- The panel says when it was last updated as a relative time under the summary; the footer shows
  the version with the update time beside it.

## 0.1.3 (2026-11-26)

- The ops panel tries again to pin itself when a pin fails: right after the hub starts, then at
  most once an hour until it works, so granting the bot Pin Messages later is enough. While the
  bot may not pin, the panel footer says so. Once pinned, an unpin by hand is left alone until the
  hub restarts.
- A failed OMP probe is tried again by itself after 5 s, 15 s and 45 s, then every 5 minutes,
  instead of waiting until the OMP executable changes. Just after an OMP update the first start
  can take longer than the probe allows; the lead now starts as soon as a later probe works.
  `cataly status` and `cataly health` say when the next try runs.
- The limits a Discord form checks (number ranges, text lengths, required fields) are worded in
  your language (`[hub] language`), in the Fill in placeholder, a refused Fill in and a refused
  Submit, like the rest of the question card.
- Voice over WebRTC no longer stops at the start of a call. Setting up a WebRTC session takes the
  provider a few seconds, and voice used to give up as soon as more than 3 s of your audio was
  waiting; it now keeps the newest 3 s until the session is up and sends them then.
- `cataly update` and `cataly rollback` rewrite the user service Cataly created (systemd unit or
  launchd agent) with the definition of the version they switch to, and have the service manager
  read it again before they start the hub, so a new definition (such as the single malloc arena)
  needs no `cataly service enable`. The new `cataly service refresh` does this; a version from
  before it keeps the definition as it is.

## 0.1.2 (2026-11-26)

- The lead resumes after an update or restart even when its session was started in another folder
  than today's default: it reopens in the folder its session recorded. OMP's per-session folder
  next to the session file never blocks a resume.
- The message after an update and the `cataly update` line say how the lead came back: resumed, or
  started fresh with the reason. Lanes that run again are named.
- `#cataly-ops` is a status panel instead of a stream of one-line notices: one pinned embed in
  your language with the host, usage per provider, the lead and lanes, job health and the last
  three events, edited in place at most once a minute. Owner-only buttons refresh it, show the
  full usage table and mute alerts for an hour. Alerts are separate small posts only for what is
  worth a ping (the host over the alert level for five minutes, a quota hold, a job failing twice,
  a refused backup, GitHub news, new mail), at most one per kind an hour, edited to "resolved"
  when the condition clears. `[ops]` sets the room, the mute length and which alerts post.
- The pressure job raises its alert after five minutes over the line, and ready, busy and alert
  states change only once the load crosses back 10 points, so a load near a line no longer
  flips them every tick.
- Setup also gives the Discord application Cataly's avatar as its icon, under the same rule as
  the bot's images: an icon you set yourself is kept until `cataly setup --profile`.
- No more approval requests for Cataly's own tools: the lead and lanes call them directly, and
  OMP runs them without asking. A shell line that names them is refused at once with a pointer
  to the direct call, instead of asking you.
- Approvals follow your own OMP settings (decision 19): Cataly no longer forces OMP's
  `always-ask` and keeps no list of its own, so OMP asks exactly when your OMP configuration (or
  its default) says so. Read-only shell commands run without a prompt under OMP's default, and
  every dialog OMP does open still reaches you in Discord.
- The Discord approval card speaks your language (`[hub] language`): "권한 요청", the tool and the
  command in a code block, long commands cut cleanly, buttons "이번만 허용" / "거부".
- On a Discord question card, the option OMP marks as recommended says so in your language
  ("(추천)" or "(recommended)") on its button or menu option and in the card text; a long option
  is cut to fit, never the mark. Nothing is added when OMP recommends none.
- Typed answers to question cards: the hints and replies around them follow your language, and a
  card with several questions or fields takes a typed reply to one question's part (or to the
  only part still open), as an option number, a label or, where OMP allows, your own text; the
  other parts stay open and the menus still work.
- Setup's Discord invite asks for Pin Messages, so the ops panel can pin its message; without it
  the panel still posts and edits in place, unpinned.

## 0.1.1 (2026-11-26)

- One-command setup: `cataly setup` runs the whole first run (owner-only folders, the Discord
  steps, defaults, the home backup, the user service) after one summary and one yes; a re-run
  changes nothing, and a home backup you turned off stays off.
- Bot avatar and banner: setup gives the bot Cataly's images and keeps ones you set yourself.
- Per-provider quota gate: a provider near its quota holds only the work that uses it.
- The lead's tool is `cataly_lead`, so OMP's tool command no longer shadows the `cataly` CLI and
  the lead can record through it from its shell.
- Update notice: a newer release is announced once in your Discord home room, in your language
  (`[hub] language`, `ko` or `en`), with an optional `[update] template`.
- Plain `cataly update` works while the hub runs: it stops the hub in order (never a busy
  session; after 60 s it says which session it waits for), switches, starts the new hub the way
  the old one ran and switches back if it does not answer within 30 s. The lead and lanes resume
  on their own session files with their history and goals. `--no-restart` installs without
  touching the hub; `cataly rollback` restarts the same way.
- After an update or a rollback the hub says so once in your home room, with the sessions it
  resumed (`[update] updated_template` changes the update's wording).
