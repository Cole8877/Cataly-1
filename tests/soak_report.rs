//! The weekly soak's issue keeper (`scripts/soak-report.sh`) with `--dry-run` against the fake
//! `gh`: a soak over budget or unable to measure opens the tracking issue or updates the open one
//! under its own title, a passing soak closes it, and an issue a person opened, or one without the
//! marker, is never touched. Nothing contacts GitHub.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use serde_json::{Value, json};
use support::TempRoot;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const MARKER: &str = "<!-- cataly-soak-tracking -->";
const BOT: &str = "github-actions[bot]";
const RUN_URL: &str = "https://github.com/o/r/actions/runs/9";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const FIGURES: &str = "SOAK hub_soak: slope per 1000 iterations after warm-up: anon 12000.0 KiB";

/// The fake `gh` in a temporary folder, with the open issues of the repository `o/r`.
struct Fake {
    root: TempRoot,
}

impl Fake {
    fn new(issues: &Value) -> Self {
        let root = TempRoot::new("soakr");
        let gh = root.join("gh");
        std::fs::copy(format!("{ROOT}/tests/support/fake-gh"), &gh).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::create_dir(root.join("gh-data")).unwrap();
        std::fs::write(
            root.join("gh-data/repos_o_r_issues.json"),
            issues.to_string(),
        )
        .unwrap();
        std::fs::write(root.join("figures.txt"), format!("{FIGURES}\n")).unwrap();
        Self { root }
    }

    /// Runs the script with `--dry-run` for `verdict` and returns its stdout; it must succeed.
    fn script(&self, verdict: &str) -> String {
        let path = format!("{}:{}", self.root.display(), std::env::var("PATH").unwrap());
        let out = Command::new("sh")
            .arg(format!("{ROOT}/scripts/soak-report.sh"))
            .args(["--dry-run", verdict, RUN_URL, SHA])
            .arg(self.root.join("figures.txt"))
            .env("PATH", path)
            .env("GITHUB_REPOSITORY", "o/r")
            .output()
            .unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(
            out.status.success(),
            "{stdout}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    }

    /// The commands the script would run for `verdict`, in order, without the temporary body
    /// file's path.
    fn commands(&self, verdict: &str) -> Vec<String> {
        self.script(verdict)
            .lines()
            .filter_map(|l| l.strip_prefix("dry run: "))
            .map(|c| c.split(" --body-file ").next().unwrap().to_string())
            .collect()
    }
}

fn issue(number: u64, login: &str, title: &str, body: &str) -> Value {
    json!({ "number": number, "title": title, "user": { "login": login }, "body": body })
}

#[test]
fn over_budget_opens_the_tracking_issue_with_the_figures() {
    let fake = Fake::new(&json!([]));
    assert_eq!(
        fake.commands("over"),
        ["gh issue create -R o/r --title Soak over budget"]
    );
    let out = fake.script("over");
    let (_, body) = out.split_once("--- issue body\n").expect(&out);
    assert!(body.starts_with(MARKER), "{body}");
    assert!(body.contains("passed its budget"), "{body}");
    assert!(body.contains(RUN_URL) && body.contains(SHA), "{body}");
    assert!(body.contains(FIGURES), "{body}");
}

#[test]
fn a_failed_measurement_updates_the_open_issue_under_its_own_title() {
    let fake = Fake::new(&json!([issue(
        14,
        BOT,
        "Soak over budget",
        &format!("{MARKER}\nold")
    )]));
    assert_eq!(
        fake.commands("broken"),
        ["gh issue edit 14 -R o/r --title Soak could not measure"]
    );
    let out = fake.script("broken");
    assert!(out.contains("could not measure"), "{out}");
    assert!(!out.contains("passed its budget"), "{out}");
}

#[test]
fn a_pass_closes_the_tracking_issue() {
    let fake = Fake::new(&json!([
        { "number": 13, "title": "Soak over budget", "pull_request": {},
          "user": { "login": BOT }, "body": MARKER },
        issue(14, BOT, "Soak over budget", MARKER),
    ]));
    assert_eq!(
        fake.commands("pass"),
        [format!(
            "gh issue close 14 -R o/r --comment The soak is within its budget again: {RUN_URL}."
        )]
    );
}

#[test]
fn issues_a_person_opened_or_without_the_marker_are_left_alone() {
    let fake = Fake::new(&json!([
        issue(20, "someone", "Soak over budget", MARKER),
        issue(21, BOT, "Soak over budget", "no marker here"),
    ]));
    assert_eq!(fake.commands("pass"), Vec::<String>::new());
    assert_eq!(
        fake.commands("over"),
        ["gh issue create -R o/r --title Soak over budget"]
    );
}
