#!/usr/bin/env python3
"""Tests for guard.py: python3 .claude/hooks/test_guard.py. They run in a throwaway repository, so the result doesn't
depend on the checkout's branch or tags. Nothing is pushed."""
import json
import os
import subprocess
import sys
import tempfile

GUARD = os.path.join(os.path.dirname(os.path.abspath(__file__)), "guard.py")

DENY = [
    "git push --force origin x",
    "git push -uf origin x",
    "git push origin +x",
    "git -C ../x push --force origin +master",
    "git push --all origin",
    "git push --mirror origin",
    "git push origin 'refs/heads/*:refs/heads/*'",
    "git push origin :",
    "git push --tags --force origin x",
    "gh pr merge 1; git push --force origin x",
    "git push origin master && git push --all origin",
    "timeout 60 git push --force origin x",
    "bash -c 'git push --force origin x'",
    "echo \"$(git push --force origin x)\"",
    "cat <<EOF\ntext\nEOF\ngit push --force origin x",
    "git push --force origin x 2>&1 | tail -3",
    "echo a &>log; git push -f origin x",
]
ASK = [
    "git push origin master",
    "git push origin HEAD:master",
    "cd x && git push upstream HEAD:refs/heads/master",
    "git push origin :master",
    "git push --delete origin master",
    "git push origin heads/master",
    "git push --force-with-lease origin master",
    "git push origin refs/tags/v1 master",
    "git push --tags origin master",
    "git push --follow-tags origin x",
    "git push origin tag v9.9",
    "git push origin v1.0",
    "timeout 60 git push origin master",
    "timeout -k 5 60 git push origin master",
    "sudo -u me git push origin master",
    "env A=1 git push origin master",
    "A=1 git push origin master",
    "bash -lc \"git push origin master\"",
    "eval git push origin master",
    "git --git-dir x push origin master",
    "git -c a=b push origin master",
    "if true; then git push origin master; fi",
    "(git push origin master)",
    "git \\\n  push origin master",
    "cd on-master && git push",
    "cd on-master && git push origin 2>&1",
    "cd on-master && git push > log origin",
    "git commit -m \"$(cat <<'EOF'\ndon't (stop\nEOF\n)\" && git push origin master",
    "echo $((1 + 2)) && git push origin master",
    "cat <<A <<B\n'\nA\n(\nB\ngit push origin master",
    "git -C on-master push origin HEAD",
    "gh pr merge 12 --squash",
    "gh -R a/b pr merge 5",
    "gh pr -R a/b merge 5",
    "gh release create v1.0.0",
    "gh release --repo a/b create v1",
    "gh api -X PUT repos/a/b/pulls/5/merge",
    "gh api repos/a/b/git/refs -f ref=refs/tags/v1",
    "gh api repos/a/b/releases -f tag_name=v1",
    "gh api graphql -f query='mutation{mergePullRequest(input:{})}'",
    "release/publish.sh 1.0.16",
    "bash release/publish.sh 1.0.16",
]
ALLOW = [
    "git push",
    "git push -u origin topic",
    "git push origin develop",
    "git push upstream HEAD:fix/some-pr-branch",
    "git push --force-with-lease origin topic",
    "git push origin topic 2>&1 | tail -1",
    "git commit -m 'merge master' && git log",
    "git commit -m 'a\ngit push --force origin x'",
    "git commit -F - <<'EOF'\ngit push --force origin x\nEOF",
    "gh pr comment 5 --body \"never run; git push --force origin x\"",
    "grep -n 'git push origin master' notes.md",
    "echo it # git push origin master",
    "git commit -m \"$(cat <<'EOF'\ndon't git push --force origin x\ngit push --force origin x\nEOF\n)\"",
    "gh pr view 12 --json state",
    "gh release list",
    "gh api repos/a/b/releases",
    "gh api repos/a/b/pulls/5/comments -f body=x",
    "cat release/publish.sh",
]


def run(cwd, command):
    out = subprocess.run([sys.executable, GUARD], text=True, capture_output=True, check=True, input=json.dumps(
        {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": cwd})).stdout
    return json.loads(out)["hookSpecificOutput"]["permissionDecision"] if out else "allow"


def repo(path, branch):
    for args in (["init", "-q", "-b", branch, path],
                 ["-C", path, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
                  "commit", "-q", "--allow-empty", "-m", "t"], ["-C", path, "tag", "--no-sign", "v1.0"]):
        subprocess.run(["git", *args], check=True, capture_output=True)


fails = total = 0
with tempfile.TemporaryDirectory() as tmp:
    repo(tmp, "topic")
    repo(os.path.join(tmp, "on-master"), "master")
    for want, cases in (("deny", DENY), ("ask", ASK), ("allow", ALLOW)):
        for command in cases:
            total += 1
            got = run(tmp, command)
            if got != want:
                fails += 1
                print(f"FAIL {command!r}: got {got}, want {want}")
print(f"{total - fails}/{total} pass")
sys.exit(1 if fails else 0)
