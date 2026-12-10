#!/usr/bin/env python3
"""PreToolUse guard for agent sessions (rules in AGENTS.md).

Denies: force pushes (--force-with-lease is allowed), git push --all / --mirror and wildcard pushes.
Asks first: pushes to master, tag pushes, PR merges, release changes, gh api writes that do the same.

It reads the command text, so it catches slips, not intent: an alias or a script can still do any of this.
"""
import json
import os
import re
import subprocess
import sys

PROTECTED = {"master"}
ASKS = []
KEYWORDS = {"!", "{", "if", "then", "else", "elif", "while", "until", "do", "time"}
# Commands that run the command after them, with their options that take a value.
WRAPPERS = {
    "sudo": {"-u", "-g", "-h", "-p", "-C", "-D"}, "env": {"-u", "-C", "--unset", "--chdir"}, "command": set(),
    "exec": {"-a"}, "builtin": set(), "nohup": set(), "setsid": set(), "nice": {"-n"}, "ionice": {"-c", "-n"},
    "stdbuf": {"-i", "-o", "-e"}, "timeout": {"-k", "-s", "--kill-after", "--signal"},
    "xargs": {"-I", "-n", "-P", "-L", "-d", "-a", "-s"},
}
SHELLS = {"bash", "sh", "zsh", "dash"}


def decide(kind, reason):
    """A deny ends the check at once; an ask waits, so a deny later in the command wins."""
    if kind == "ask":
        ASKS.append(reason)
        return
    emit(kind, reason)


def emit(kind, reason):
    print(json.dumps({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": kind,
        "permissionDecisionReason": reason,
    }}))
    sys.exit(0)


def git(cwd, *args):
    r = subprocess.run(["git", "-C", cwd, *args], capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else ""


HEREDOC = re.compile(r"<<(?!<)-?\s*(['\"]?)([\w.-]+)\1")
REDIRECT = re.compile(r"(&>>?|>>|>&|>\||<&|<<<|<>|>|<)(\d+(?!\w)|-)?\s*")


def skip_heredocs(text, i, tags):
    """The end of the heredoc bodies that start after the newline at i."""
    for tag in tags:
        m = re.compile(r"^\t*" + re.escape(tag) + r"$", re.M).search(text, i + 1)
        i = m.end() if m else len(text)
    return i


def substitution(text, i):
    """The end of the $( ... ) whose body starts at i (the index of its closing parenthesis)."""
    depth, quote, tags = 1, "", []
    while i < len(text):
        c = text[i]
        if c == "\\" and quote != "'":
            i += 1
        elif not quote and (m := HEREDOC.match(text, i)):
            tags.append(m.group(2))
            i = m.end() - 1
        elif not quote and c == "\n" and tags:
            i, tags = skip_heredocs(text, i, tags) - 1, []
        elif quote:
            quote = "" if c == quote else quote
        elif c in "'\"":
            quote = c
        elif c in "()":
            depth += 1 if c == "(" else -1
            if depth == 0:
                break
        i += 1
    return i


def commands(text):
    """The simple commands of a shell text as word lists, those in $( ) and backticks too. Quoted text stays one word
    and heredoc bodies are left out."""
    out, words, word, quote, heredocs, target = [], [], None, "", [], False
    i = 0

    def end_word():
        nonlocal word, target
        if word is not None:
            if not target:
                words.append(word)
            word, target = None, False

    def end_command():
        nonlocal words, target
        end_word()
        target = False
        if words:
            out.append(words)
        words = []

    while i < len(text):
        c = text[i]
        if c == "\\" and quote != "'":
            nxt = text[i + 1:i + 2]
            if nxt != "\n":
                word = (word or "") + nxt
            i += 2
            continue
        if quote != "'" and text.startswith("$(", i):
            j = substitution(text, i + 2)
            out += commands(text[i + 2:j])
            word = (word or "") + "$()"
            i = j + 1
            continue
        if quote != "'" and c == "`":
            j = text.find("`", i + 1)
            j = len(text) if j < 0 else j
            out += commands(text[i + 1:j])
            word = (word or "") + "$()"
            i = j + 1
            continue
        if quote:
            if c == quote:
                quote = ""
            else:
                word += c
        elif c in "'\"":
            quote, word = c, word or ""
        elif m := HEREDOC.match(text, i):
            end_word()
            heredocs.append(m.group(2))
            i = m.end()
            continue
        elif m := REDIRECT.match(text, i):
            if word is not None and word.isdigit():
                word = None
            end_word()
            # The file after it isn't an argument.
            target = not m.group(2)
            i = m.end()
            continue
        elif c == "#" and word is None:
            j = text.find("\n", i)
            i = len(text) if j < 0 else j
            continue
        elif c in "\n;|&()":
            end_command()
            if c == "\n":
                if heredocs:
                    i, heredocs = skip_heredocs(text, i, heredocs) - 1, []
        elif c.isspace():
            end_word()
        else:
            word = (word or "") + c
        i += 1
    end_command()
    return out


def unwrap(words):
    """The command without assignments, shell keywords and wrappers (timeout 60 ..., sudo ...)."""
    while words:
        if words[0] in KEYWORDS or re.match(r"^\w+=", words[0]):
            words = words[1:]
            continue
        name = os.path.basename(words[0])
        if name not in WRAPPERS:
            break
        values, words = WRAPPERS[name], words[1:]
        while words and (words[0].startswith("-") or re.match(r"^\w+=", words[0])):
            words = words[2:] if words[0] in values else words[1:]
        if name == "timeout":
            words = words[1:]
    return words


def check_push(args, cwd):
    """args: the words after `push`."""
    pos, flags = [], set()
    it = iter(args)
    for a in it:
        if a in ("-o", "--push-option", "--repo", "--receive-pack", "--exec"):
            next(it, None)
        elif a.startswith("-"):
            flags.add(a.split("=")[0])
        else:
            pos.append(a)
    specs = pos[1:]
    if "--force" in flags or any(re.fullmatch(r"-[a-zA-Z]*f[a-zA-Z]*", f) for f in flags) or any(
            s.startswith("+") for s in specs):
        decide("deny", "Force push. Merge master into the branch instead; --force-with-lease is allowed (AGENTS.md).")
    if flags & {"--all", "--mirror", "--branches"} or any("*" in s or s == ":" for s in specs):
        decide("deny", "This push can reach master; push one topic branch.")
    if flags & {"--tags", "--follow-tags"}:
        decide("ask", "Pushing tags publishes a release point; it needs the maintainer's OK.")
    current = git(cwd, "rev-parse", "--abbrev-ref", "HEAD")
    if not specs:
        specs = [current, git(cwd, "rev-parse", "--abbrev-ref", "@{push}").partition("/")[2]]
    tag = False
    for spec in specs:
        if spec == "tag":
            tag = True
            continue
        src, _, dst = spec.partition(":")
        dst = dst or src
        if dst in ("HEAD", "@"):
            dst = current
        if tag or dst.startswith("refs/tags/") or (
                dst and not dst.startswith("refs/") and git(cwd, "show-ref", "--verify", "refs/tags/" + dst)):
            decide("ask", f"Pushing tag {dst} needs the maintainer's OK.")
        elif dst.removeprefix("refs/").removeprefix("heads/") in PROTECTED:
            decide("ask", f"A push to '{dst}' needs the maintainer's OK. Otherwise push a topic branch and open a PR "
                   "(AGENTS.md).")
        tag = False


def check_git(args, cwd):
    while args and args[0].startswith("-"):
        if args[0] == "-C" and len(args) > 1:
            cwd = os.path.join(cwd, args[1])
        args = args[2:] if args[0] in ("-C", "-c", "--git-dir", "--work-tree", "--namespace") else args[1:]
    if args and args[0] == "push":
        check_push(args[1:], cwd)


def check_gh(args):
    words, it = [], iter(args)
    for a in it:
        if a in ("-R", "--repo"):
            next(it, None)
        elif not a.startswith("-"):
            words.append(a)
    if words[:2] == ["pr", "merge"]:
        decide("ask", "Merging a PR needs the maintainer's OK.")
    elif words[:1] == ["release"] and words[1:2] and words[1] in ("create", "new", "edit", "upload", "delete",
                                                                  "delete-asset"):
        decide("ask", "Release changes need the maintainer's OK.")
    elif words[:1] == ["api"]:
        text = " ".join(args)
        method = re.search(r"(?:^| )(?:-X|--method)[ =]?(\w+)", text)
        fields = re.search(r"(?:^| )(?:-[fF]|--(?:raw-)?field|--input)", text)
        writes = method.group(1).upper() != "GET" if method else bool(fields)
        if re.search(r"mergePullRequest|enablePullRequestAutoMerge|mergeBranch|(create|update|delete)Ref|"
                     r"createCommitOnBranch", text) or (writes and re.search(
                r"/pulls/\d+/merge\b|/merges\b|/merge-upstream\b|/releases\b|/git/refs\b|/contents/", text)):
            decide("ask", "This API call merges, changes refs or files, or changes a release; it needs the maintainer's "
                   "OK.")


def check_bash(text, cwd, depth=0):
    for words in commands(text):
        words = unwrap(words)
        if not words:
            continue
        prog, args = os.path.basename(words[0]), words[1:]
        if prog == "cd" and args:
            cwd = os.path.join(cwd, os.path.expanduser(args[-1]))
        elif prog == "eval" and depth < 5:
            check_bash(" ".join(args), cwd, depth + 1)
        elif prog in SHELLS and depth < 5:
            c = next((n for n, a in enumerate(args) if re.fullmatch(r"-[a-z]*c", a)), None)
            if c is not None and c + 1 < len(args):
                check_bash(args[c + 1], cwd, depth + 1)
            elif any(a.endswith("release/publish.sh") for a in args):
                decide("ask", "Publishing a release needs the maintainer's OK.")
        elif prog == "git":
            check_git(args, cwd)
        elif prog == "gh":
            check_gh(args)
        elif prog == "publish.sh":
            decide("ask", "Publishing a release needs the maintainer's OK.")


def main():
    data = json.load(sys.stdin)
    if data.get("tool_name") == "Bash":
        check_bash(data.get("tool_input", {}).get("command", ""), data.get("cwd") or ".")
    if ASKS:
        emit("ask", " ".join(dict.fromkeys(ASKS)))


if __name__ == "__main__":
    main()
