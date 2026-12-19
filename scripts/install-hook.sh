#!/usr/bin/env bash
#
# Installs the post-checkout shim in the clone's shared hooks directory (`just setup` runs this).
#
# The shim runs for every `git worktree add`, whatever commit the worktree starts from, so a
# worktree cut from a branch without `.githooks/` is still set up. It runs that worktree's own
# `.githooks/post-checkout` when it has one, else the main checkout's `scripts/worktree-setup.sh`.
# It also removes a `core.hooksPath=.githooks` left by an earlier version of this setup.
# Another post-checkout hook already there is never overwritten.

set -euo pipefail

marker="# worktree-setup shim"
hooks="$(git rev-parse --path-format=absolute --git-common-dir)/hooks"
hook="$hooks/post-checkout"

if [[ "$(git config --local --get core.hooksPath || true)" == ".githooks" ]]; then
    git config --local --unset core.hooksPath
fi

if [[ -e "$hook" ]] && ! grep -qF "$marker" "$hook"; then
    echo "install-hook: $hook already exists and is not ours; left alone." >&2
    echo "install-hook: to chain it, add this line to it: scripts/worktree-setup.sh \"\$PWD\"" >&2
    exit 0
fi

mkdir -p "$hooks"
cat > "$hook" << 'SHIM'
#!/usr/bin/env bash
# worktree-setup shim (installed by scripts/install-hook.sh; safe to delete)
[[ "$1" =~ ^0+$ ]] || exit 0
new="$PWD"
common="$(git rev-parse --path-format=absolute --git-common-dir 2> /dev/null)" || exit 0
main="$(dirname "$common")"

if [[ -x "$new/.githooks/post-checkout" ]]; then
    "$new/.githooks/post-checkout" "$@" || true
elif [[ -x "$main/scripts/worktree-setup.sh" ]]; then
    "$main/scripts/worktree-setup.sh" "$new" || true
fi

exit 0
SHIM
chmod +x "$hook"
echo "install-hook: installed $hook"

if hooks_path="$(git config --show-origin --get core.hooksPath)"; then
    echo "install-hook: git will not run $hook while core.hooksPath is set: $hooks_path" >&2
    echo "install-hook: unset it, or copy the hook into that directory" >&2
    exit 1
fi
