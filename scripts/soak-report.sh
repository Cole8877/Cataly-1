#!/bin/sh
# Keeps the weekly soak's one tracking issue in step with its verdict. `.github/workflows/soak.yml`
# runs it after the soak, on the default branch only:
#
#   sh scripts/soak-report.sh [--dry-run] <verdict> <run-url> <commit> <figures-file>
#
# <verdict> is `pass` (the soak ran and stayed within its budget), `over` (it ran and a figure
# passed the budget) or `broken` (it could not measure: the build, the setup or the run failed,
# timed out or printed no verdict). `over` and `broken` open the tracking issue, titled "Soak over
# budget" or "Soak could not measure", or update the open one with that title, the run, the commit
# and the soak's figures; `pass` closes it.
#
# The tracking issue is an open issue written by the workflow (author github-actions[bot]) whose
# body carries the marker below; an issue a person opened is never edited or closed, whatever its
# title.
#
# --dry-run changes nothing: it prints the issue body and each gh command that would change
# something.
#
# Needs gh (authenticated through GH_TOKEN), jq and GITHUB_REPOSITORY=<owner>/<name>.
set -eu
export LC_ALL=C

MARKER="<!-- cataly-soak-tracking -->"
BOT="github-actions[bot]"

dry=
if [ "${1:-}" = --dry-run ]; then
	dry=1
	shift
fi
[ $# -eq 4 ] || {
	echo "usage: sh scripts/soak-report.sh [--dry-run] pass|over|broken <run-url> <commit> <figures-file>" >&2
	exit 2
}
verdict=$1 url=$2 commit=$3 figures=$4
repo=${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Runs the command, or prints it with --dry-run.
act() {
	if [ -n "$dry" ]; then
		echo "dry run: $*"
	else
		"$@"
	fi
}

case $verdict in
pass) ;;
over) title="Soak over budget" ;;
broken) title="Soak could not measure" ;;
*)
	echo "soak-report: unknown verdict $verdict" >&2
	exit 2
	;;
esac

gh api --paginate "repos/$repo/issues?state=open&per_page=100" >"$tmp/issues.json"
issue=$(jq -rs --arg bot "$BOT" --arg m "$MARKER" 'add // []
	| map(select(.pull_request == null and .user.login == $bot and ((.body // "") | contains($m))))
	| (.[0].number // empty)' "$tmp/issues.json")

if [ "$verdict" = pass ]; then
	[ -z "$issue" ] || act gh issue close "$issue" -R "$repo" --comment "The soak is within its budget again: $url."
	exit 0
fi

{
	echo "$MARKER"
	if [ "$verdict" = over ]; then
		echo "The weekly hub soak (\`tests/soak.rs\`, \`.github/workflows/soak.yml\`) ran and passed its budget."
	else
		echo "The weekly hub soak (\`tests/soak.rs\`, \`.github/workflows/soak.yml\`) could not measure: the build, the setup or the run failed, timed out or printed no verdict. Its budget was not judged."
	fi
	echo
	echo "- Run: $url"
	echo "- Commit: $commit"
	echo
	echo '```'
	if grep -q . "$figures" 2>/dev/null; then cat "$figures"; else echo "(no figures; see the run)"; fi
	echo '```'
	echo
	echo "This issue closes by itself when a later soak run on the default branch is within its budget."
} >"$tmp/body.md"
if [ -n "$dry" ]; then
	echo "--- issue body"
	cat "$tmp/body.md"
	echo "---"
fi
if [ -n "$issue" ]; then
	act gh issue edit "$issue" -R "$repo" --title "$title" --body-file "$tmp/body.md"
else
	act gh issue create -R "$repo" --title "$title" --body-file "$tmp/body.md"
fi
