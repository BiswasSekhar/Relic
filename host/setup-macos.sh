#!/bin/bash
# Install a verified local payload. Uses only tools included with macOS.
main() (
    set -euo pipefail
    prefix=$HOME
    claude_config=${CLAUDE_CONFIG_DIR:-"$HOME/.claude"}
    app=''
    skills=''
    open_after=1
    register=1
    test_prefix=0
    fail() { printf 'Relic setup: %s\n' "$*" >&2; exit 1; }
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --app) [[ $# -ge 2 ]] || fail 'Missing app path.'; app=$2; shift 2 ;;
            --skills) [[ $# -ge 2 ]] || fail 'Missing skill path.'; skills=$2; shift 2 ;;
            --prefix) [[ $# -ge 2 ]] || fail 'Missing prefix.'; prefix=$2; claude_config="$prefix/.claude"; test_prefix=1; shift 2 ;;
            --claude-config) [[ $# -ge 2 ]] || fail 'Missing Claude config directory.'; claude_config=$2; shift 2 ;;
            --no-open) open_after=0; shift ;;
            --no-register) register=0; shift ;;
            *) fail "Unknown option: $1" ;;
        esac
    done
    [[ $(/usr/bin/uname -s) == Darwin ]] || fail 'This installer requires macOS.'
    mac_version=$(/usr/bin/sw_vers -productVersion)
    [[ ${mac_version%%.*} -ge 14 ]] || fail 'Relic requires macOS 14 or later.'
    [[ "$prefix" == /* && "$claude_config" == /* ]] || fail 'Installation directories must be absolute paths.'
    [[ $register -eq 1 || $test_prefix -eq 1 ]] || fail '--no-register requires an explicit test prefix.'
    [[ -d "$app" && -f "$app/Contents/MacOS/relic-opener" ]] || fail 'Relic.app is missing from this payload.'
    [[ -f "$skills/SKILL.md" && -f "$skills/scripts/pack.py" && -f "$skills/scripts/install.py" ]] || fail 'The Relic skill is incomplete.'
    /usr/bin/codesign --verify --deep --strict "$app" || fail 'Relic.app failed signature verification. Nothing was installed.'
    identifier=$(/usr/bin/plutil -extract CFBundleIdentifier raw -o - "$app/Contents/Info.plist")
    [[ "$identifier" == app.relic.opener ]] || fail 'This bundle is not the Relic host.'
    architectures=$(/usr/bin/lipo -archs "$app/Contents/MacOS/relic-opener")
    [[ " $architectures " == *' x86_64 '* && " $architectures " == *' arm64 '* ]] || fail 'The release does not contain both Mac architectures.'
    support="$prefix/Library/Application Support/Relic"
    /bin/mkdir -p "$support"
    lock="$support/setup.lock"
    /bin/mkdir "$lock" 2>/dev/null || fail "Another setup may be running. If it stopped unexpectedly, inspect and remove this lock directory before retrying: $lock"
    stages=()
    targets=("$prefix/Applications/Relic.app" "$claude_config/skills/relic" "$prefix/.agents/skills/relic")
    sources=("$app" "$skills" "$skills")
    publishing=0
    complete=0
    cleanup() {
        status=$?
        set +u
        trap - EXIT
        if [[ $complete -eq 0 && $publishing -eq 1 ]]; then
            for ((i=${#stages[@]}-1; i>=0; i--)); do
                if [[ -e "${stages[$i]}/previous" ]]; then
                    /bin/rm -rf "${targets[$i]}"
                    /bin/mv "${stages[$i]}/previous" "${targets[$i]}" || {
                        printf 'Relic setup: restore the previous copy from %s\n' "${stages[$i]}/previous" >&2
                        exit 1
                    }
                elif [[ ! -e "${stages[$i]}/new" ]]; then
                    /bin/rm -rf "${targets[$i]}"
                fi
            done
        fi
        for stage in "${stages[@]}"; do /bin/rm -rf "$stage"; done
        /bin/rmdir "$lock"
        exit "$status"
    }
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    backup="$support/Backups/setup-$(/bin/date +%Y%m%d-%H%M%S)-$$"
    labels=('Relic.app' 'claude-relic' 'codex-relic')
    # Prepare every destination and every backup before publishing any replacement.
    for ((i=0; i<${#targets[@]}; i++)); do
        target=${targets[$i]}
        [[ ! -L "$target" ]] || fail "Refusing to replace a symlink: $target"
        parent=${target%/*}
        /bin/mkdir -p "$parent"
        stage=$(/usr/bin/mktemp -d "$parent/.relic-stage.XXXXXX")
        stages+=("$stage")
        /usr/bin/ditto "${sources[$i]}" "$stage/new"
        if [[ -e "$target" ]]; then
            [[ -d "$target" ]] || fail "Expected a directory at $target"
            /bin/mkdir -p "$backup"
            /usr/bin/ditto "$target" "$backup/${labels[$i]}"
        fi
    done
    /usr/bin/codesign --verify --deep --strict "${stages[0]}/new"
    publishing=1
    for ((i=0; i<${#targets[@]}; i++)); do
        # Moving each directory on its own volume keeps replacements atomic.
        if [[ -e "${targets[$i]}" ]]; then
            /bin/mv "${targets[$i]}" "${stages[$i]}/previous"
        fi
        /bin/mv "${stages[$i]}/new" "${targets[$i]}"
    done
    if [[ $register -eq 1 ]]; then
        /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "${targets[0]}"
    fi
    complete=1
    printf 'Installed Relic: %s\n' "${targets[0]}"
    printf 'Installed Claude Code skill: %s\n' "${targets[1]}"
    printf 'Installed Codex skill: %s\n' "${targets[2]}"
    [[ ! -d "$backup" ]] || printf 'Previous copies saved in: %s\n' "$backup"
    printf '%s\n' 'Start a fresh Claude Code session with /relic or a fresh Codex session with $relic.'
    printf '%s\n' 'Python 3 is needed to package new web builds; opening existing .relic files needs only Relic.'
    if [[ $open_after -eq 1 ]]; then /usr/bin/open "${targets[0]}"; fi
)
main "$@"
