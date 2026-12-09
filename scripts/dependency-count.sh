#!/bin/sh
# Holds the number of packages Cataly links to the ceilings in scripts/dependency-ceilings (DESIGN
# 10.2: few, well-known crates). CI's `cargo deny` job runs it:
#
#   sh scripts/dependency-count.sh [ceilings-file]
#
# For each build, the default one and `--workspace --features voice`, and each release target
# (linux-x64, linux-arm64, darwin-arm64, darwin-x64), it counts the distinct packages (name and
# version, so two versions of one crate count twice) in the normal-dependency graph: what the
# binary links, with proc macros and their own dependencies, without build-only and dev-only
# crates. Each target's graph is read by name, whatever the host is, so any machine counts what CI
# counts, and a dependency added for one platform only is caught. A count above its ceiling fails;
# equal passes; lower passes and asks for the ceiling to come down. A ceilings file with a line
# that is not <build> <target> <ceiling> for a known build and target, a ceiling that is not a
# whole number of 1 to 6 digits, a build and target missing or repeated, or a cargo failure, fails
# too.
#
# Needs cargo and awk; reads only the locked graph (`cargo tree --locked`), which needs the crates'
# manifests in cargo's cache or the network to fetch them.
set -eu
export LC_ALL=C

root="$(cd "$(dirname "$0")/.." && pwd)"
ceilings="${1:-$root/scripts/dependency-ceilings}"
[ -r "$ceilings" ] || {
	echo "dependency-count: cannot read $ceilings" >&2
	exit 1
}
tmp=$(mktemp)
values=$(mktemp)
trap 'rm -f "$tmp" "$values"' EXIT

failed=
error() {
	echo "::error::dependency-count: $*" >&2
	failed=1
}

BUILDS="default voice"
TARGETS="linux-x64 linux-arm64 darwin-arm64 darwin-x64"

# The ceilings file, read once: every line that is not blank or a comment must be
# <build> <target> <ceiling> with a known build and target and a ceiling of 1 to 6 digits, each
# build and target exactly once. Prints "<build> <target> <ceiling>" lines, or the errors and
# exits 1.
read_ceilings() {
	awk -v builds="$BUILDS" -v targets="$TARGETS" '
		BEGIN {
			nb = split(builds, b, " "); nt = split(targets, t, " ")
			for (i = 1; i <= nb; i++) okb[b[i]] = 1
			for (i = 1; i <= nt; i++) okt[t[i]] = 1
		}
		/^[ \t]*(#|$)/ { next }
		{
			where = FILENAME ":" FNR ": \"" $0 "\""
			if (NF != 3) { print "::error::dependency-count: " where " is not <build> <target> <ceiling>"; bad = 1; next }
			if (!($1 in okb)) { print "::error::dependency-count: " where " names an unknown build (" builds ")"; bad = 1; next }
			if (!($2 in okt)) { print "::error::dependency-count: " where " names an unknown target (" targets ")"; bad = 1; next }
			if ($3 !~ /^[0-9][0-9]?[0-9]?[0-9]?[0-9]?[0-9]?$/) { print "::error::dependency-count: " where " has a ceiling that is not a whole number of 1 to 6 digits"; bad = 1; next }
			key = $1 " " $2
			if (key in seen) { print "::error::dependency-count: " where " repeats the " $1 " build on " $2; bad = 1; next }
			seen[key] = $3
		}
		END {
			for (i = 1; i <= nb; i++) for (j = 1; j <= nt; j++) {
				key = b[i] " " t[j]
				if (!(key in seen)) { print "::error::dependency-count: " FILENAME " has no ceiling for the " b[i] " build on " t[j]; bad = 1 }
			}
			if (bad) exit 1
			for (key in seen) print key, seen[key]
		}' "$ceilings" >"$tmp" || {
		cat "$tmp" >&2
		exit 1
	}
}

# check <build> <target> <triple> [cargo feature flags...]
check() {
	build=$1 target=$2 triple=$3
	shift 3
	max=$(awk -v k="$build $target" '$1 " " $2 == k { print $3 }' "$values")
	if ! cargo tree --locked --quiet --manifest-path "$root/Cargo.toml" --target "$triple" \
		-e normal --prefix none "$@" >"$tmp"; then
		error "cargo tree failed for the $build build on $target"
		return 0
	fi
	n=$(sed -e 's/ (\*)$//' -e 's/ (proc-macro)//' "$tmp" | grep -v '^$' | sort -u | wc -l | tr -d ' ')
	if [ "$n" -eq 0 ]; then
		error "cargo tree listed no packages for the $build build on $target"
	elif [ "$n" -gt "$max" ]; then
		error "the $build build on $target links $n packages, above its ceiling of $max. A new dependency raises \"$build $target $max\" in $ceilings in the same pull request, and that pull request says why the crate is worth it (DESIGN.md 10.2)."
	elif [ "$n" -lt "$max" ]; then
		echo "::notice::dependency-count: the $build build on $target links $n packages, below its ceiling of $max: lower it to $n in $ceilings."
	else
		echo "dependency-count: the $build build on $target links $n packages (ceiling $max)"
	fi
}

read_ceilings
cp "$tmp" "$values"

for t in linux-x64:x86_64-unknown-linux-gnu linux-arm64:aarch64-unknown-linux-gnu \
	darwin-arm64:aarch64-apple-darwin darwin-x64:x86_64-apple-darwin; do
	check default "${t%%:*}" "${t#*:}"
	check voice "${t%%:*}" "${t#*:}" --workspace --features voice
done
[ -z "$failed" ]
