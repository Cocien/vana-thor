#!/usr/bin/env bash
# The CI checks (rustfmt, clippy, tests) with short output: one line per step, failures only.
# Full logs go to target/agent-logs/.
# Usage: scripts/agent/check.sh [fmt|clippy|test]...   (default: all three)
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
logs=${CARGO_TARGET_DIR:-target}/agent-logs
mkdir -p "$logs"
tag=$(git rev-parse --abbrev-ref HEAD | tr / -)-$(date +%H%M%S)

status=0
step() {
	local name=$1; shift
	local log=$logs/$tag-$name.log
	if "$@" >"$log" 2>&1; then
		echo "$name: ok"
	else
		status=1
		echo "$name: FAILED (log $log)"
		case $name in
		fmt) grep -E '^Diff in' "$log" | head -20 ;;
		clippy) grep -E '^error' -A4 "$log" | head -40 ;;
		test) grep -E '^(test .* FAILED|failures:|error(\[|:))' "$log" | sort -u | head -40 ;;
		esac
	fi
}
steps=("$@")
[ ${#steps[@]} -gt 0 ] || steps=(fmt clippy test)
for s in "${steps[@]}"; do
	case $s in
	fmt) step fmt cargo fmt --all -- --check ;;
	clippy) step clippy cargo clippy --release --locked --all-targets ;;
	test) step test cargo test --profile ci-test --locked ;;
	*) echo "unknown step $s"; exit 2 ;;
	esac
done
exit $status
