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

    (cd "$target" && mise trust --quiet 2> /dev/null && mise install --quiet 2> /dev/null) || true

    start_codegraph "$target"
}

# Starts the index with the codegraph that mise.toml pins (else the one on PATH), detached, in its own session and with no inherited descriptors, so a caller such
# as git neither waits for it nor is held open by it. The parent records the pid, so a second run
# right after sees the first indexer.
start_codegraph() {
    local target="$1" pid_file="$1/.codegraph/init.pid" status codegraph

    codegraph="$(cd "$target" && mise which codegraph 2> /dev/null)" || codegraph="$(command -v codegraph || true)"

    if [[ -z "$codegraph" ]]; then
        note "codegraph not found on PATH; skipping the index (install it, then rerun this script)"
        return 0
    fi

    if [[ -f "$pid_file" ]] && kill -0 "$(cat "$pid_file")" 2> /dev/null; then
        return 0
    fi

    status="$("$codegraph" status "$target" 2> /dev/null)" || true

    if [[ "$status" == *"Not initialized"* ]]; then
        mkdir -p "$target/.codegraph" || return 1
        (
            cd "$target"
            setsid nohup "$codegraph" init -y . < /dev/null > .codegraph/init.log 2>&1 &
            echo $! > .codegraph/init.pid
        )
        note "indexing with codegraph in the background (log: $target/.codegraph/init.log)"
    fi
}

setup "$@" || note "setup did not finish; rerun scripts/worktree-setup.sh"
exit 0
