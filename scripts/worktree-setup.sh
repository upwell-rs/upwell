#!/usr/bin/env bash
#
# Sets up a checkout or git worktree: safe to run any number of times, never fails its caller.
#
#   worktree-setup.sh [path]      path defaults to the current checkout
#
#   - copies the gitignored `.env` from the main checkout when the target has none (it carries the
#     commit identity that `mise exec -- git` loads);
#   - runs `mise trust`;
#   - starts `codegraph init -y` detached in the background when `codegraph` is installed and the
#     checkout has no index yet; the output goes to `.codegraph/init.log` (ignored), so creating a
#     worktree is never held up by the indexing. Without `codegraph` it prints one line and goes on.
#
# `.githooks/post-checkout` runs this for every new worktree once `just setup` has set
# `core.hooksPath`; `scripts/worktree.sh add` runs it too. Nothing here is specific to one
# repository, so the same files serve its sibling repositories.

set -euo pipefail

note() {
    echo "worktree-setup: $1" >&2
}

setup() {
    local target common main

    target="$(cd "${1:-.}" && pwd -P)"
    common="$(git -C "$target" rev-parse --path-format=absolute --git-common-dir)"
    main="$(dirname "$common")"

    if [[ ! -e "$target/.env" && "$target" != "$main" && -f "$main/.env" ]]; then
        cp "$main/.env" "$target/.env"
        note "copied .env from $main"
    fi

    (cd "$target" && mise trust --quiet 2> /dev/null) || true

    start_codegraph "$target"
}

start_codegraph() {
    local target="$1" pid_file="$1/.codegraph/init.pid"

    if ! command -v codegraph > /dev/null 2>&1; then
        note "codegraph not found on PATH; skipping the index (install it, then rerun this script)"
        return 0
    fi

    if [[ -d "$target/.codegraph" && -f "$pid_file" ]] && kill -0 "$(cat "$pid_file")" 2> /dev/null; then
        return 0
    fi

    if codegraph status "$target" 2> /dev/null | grep -q "Not initialized"; then
        mkdir -p "$target/.codegraph"
        # Detached with its own session and no inherited descriptors, so a caller such as git
        # neither waits for it nor is held open by it.
        (
            cd "$target"
            setsid nohup bash -c 'echo $$ > .codegraph/init.pid; exec codegraph init -y .' \
                < /dev/null > .codegraph/init.log 2>&1 &
        )
        note "indexing with codegraph in the background (log: $target/.codegraph/init.log)"
    fi
}

setup "$@" || note "setup did not finish; rerun scripts/worktree-setup.sh"
exit 0
