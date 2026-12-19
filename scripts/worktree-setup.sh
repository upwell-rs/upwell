#!/usr/bin/env bash
#
# Sets up a checkout or git worktree: safe to run any number of times, never fails its caller.
#
#   worktree-setup.sh [path]      path defaults to the current checkout
#
#   - copies the gitignored `.env` from the main checkout when the target has none (it carries the
#     commit identity that `mise exec -- git` loads);
#   - runs `mise trust` and `mise install` (mise.toml pins codegraph);
#   - starts `codegraph init -y` detached in the background when codegraph is found and the
#     checkout has no index yet; the output goes to `.codegraph/init.log` (ignored), so creating a
#     worktree is never held up by the indexing. Without `codegraph` it prints one line and goes on.
#
# `just setup` installs a shim in the clone's hooks directory (scripts/install-hook.sh) that runs
# this for every new worktree, whatever commit it starts from; `scripts/worktree.sh add` runs it
# too. Nothing here is specific to one repository, so the same files serve its sibling repositories.

set -euo pipefail

note() {
    echo "worktree-setup: $1" >&2
}

setup() {
    local target common main

    target="$(cd "${1:-.}" 2> /dev/null && pwd -P)" || { note "no such directory: ${1:-.}"; return 1; }
    common="$(git -C "$target" rev-parse --path-format=absolute --git-common-dir 2> /dev/null)" \
        || { note "not a git checkout: $target"; return 1; }
    main="$(dirname "$common")"

    if [[ ! -e "$target/.env" && "$target" != "$main" && -f "$main/.env" ]]; then
        cp "$main/.env" "$target/.env" || return 1
        note "copied .env from $main"
    fi

    (cd "$target" && mise trust --quiet) || note "mise trust failed in $target; run: mise trust"
    (cd "$target" && mise install --quiet) \
        || note "mise install failed in $target; the pinned codegraph may be missing, run: mise install"

    start_codegraph "$target"
}

# True when the pid in `$1` is a live indexer launched from the checkout `$2`, not a reused pid:
# its working directory is that checkout (Linux), else its command line mentions codegraph.
indexer_running() {
    local pid cwd

    [[ -f "$1" ]] && pid="$(cat "$1")" && [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    kill -0 "$pid" 2> /dev/null || return 1

    if cwd="$(readlink "/proc/$pid/cwd" 2> /dev/null)"; then
        [[ "$cwd" == "$2" ]]
    else
        [[ "$(ps -p "$pid" -o command= 2> /dev/null)" == *codegraph* ]]
    fi
}

# Starts the index with the codegraph that mise.toml pins (else the one on PATH), detached in its own
# session with no inherited descriptors, so a caller such as git neither waits for it nor is held
# open by it. The pid in `.codegraph/init.pid` is the session and process-group leader, so the whole
# group (the launcher and the indexer under it) can be stopped; the launcher deletes the file when
# the indexer exits. The parent writes it too, so a second run right away sees the first indexer.
start_codegraph() {
    local target="$1" pid_file="$1/.codegraph/init.pid" status codegraph

    if codegraph="$(cd "$target" && mise which codegraph 2> /dev/null)"; then
        :
    elif codegraph="$(command -v codegraph)"; then
        note "using codegraph from PATH, not the version pinned in mise.toml"
    else
        note "codegraph not found on PATH; skipping the index (install it, then rerun this script)"
        return 0
    fi

    if indexer_running "$pid_file" "$target"; then
        return 0
    fi

    rm -f "$pid_file"
    status="$("$codegraph" status "$target" 2> /dev/null)" || true

    if [[ "$status" == *"Not initialized"* ]]; then
        mkdir -p "$target/.codegraph" || return 1
        (
            cd "$target"
            setsid nohup sh -c '
                n=0
                while [ ! -s .codegraph/init.pid ] && [ "$n" -lt 100 ]; do sleep 0.05; n=$((n + 1)); done
                "$1" init -y .
                rm -f .codegraph/init.pid
            ' sh "$codegraph" < /dev/null > .codegraph/init.log 2>&1 &
            echo $! > .codegraph/init.pid
        )
        note "indexing with codegraph in the background (log: $target/.codegraph/init.log)"
    fi
}

setup "$@" || note "setup did not finish; rerun scripts/worktree-setup.sh"
exit 0
