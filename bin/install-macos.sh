#!/bin/bash
# Release packaging replaces this tag. Keep installation inside main so a truncated
# curl download cannot start installing before the full script has been received.
main() (
    set -euo pipefail
    release_tag='__RELIC_RELEASE_TAG__'
    download_base=''
    setup_args=()
    fail() { printf 'Relic setup: %s\n' "$*" >&2; exit 1; }
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --download-base) [[ $# -ge 2 ]] || fail 'Missing download base URL.'; download_base=$2; shift 2 ;;
            --prefix|--claude-config) [[ $# -ge 2 ]] || fail "Missing value for $1."; setup_args+=("$1" "$2"); shift 2 ;;
            --no-open|--no-register) setup_args+=("$1"); shift ;;
            --help) printf '%s\n' 'Usage: install-macos.sh [--no-open] [--prefix DIRECTORY] [--claude-config DIRECTORY]' 'Advanced: --download-base URL selects a release mirror; --no-register requires a test prefix.'; exit 0 ;;
            *) fail "Unknown option: $1" ;;
        esac
    done
    [[ $(/usr/bin/uname -s) == Darwin ]] || fail 'This installer requires macOS.'
    mac_version=$(/usr/bin/sw_vers -productVersion)
    [[ ${mac_version%%.*} -ge 14 ]] || fail 'Relic requires macOS 14 or later.'
    case "$(/usr/bin/uname -m)" in x86_64|arm64) ;; *) fail 'Relic supports Intel and Apple Silicon Macs.' ;; esac
    [[ "$release_tag" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || fail 'This is installer source. Use the installer attached to a GitHub release.'
    [[ -n "$download_base" ]] || download_base="https://github.com/BiswasSekhar/Relic/releases/download/$release_tag"
    download_base=${download_base%/}
    case "$download_base" in
        https://*) protocols='=https' ;;
        http://127.0.0.1:*|http://localhost:*) protocols='=http' ;;
        *) fail 'Release URLs must use HTTPS (HTTP is supported only for localhost testing).' ;;
    esac
    temp=$(/usr/bin/mktemp -d "${TMPDIR:-/tmp}/relic-download.XXXXXX")
    trap '/bin/rm -rf "$temp"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    archive_name='relic-macos-universal.tar.gz'
    download() {
        /usr/bin/curl --fail --location --silent --show-error --retry 3 \
            --connect-timeout 20 --max-time 600 --proto "$protocols" \
            "$download_base/$1" --output "$temp/$1"
    }
    printf 'Downloading Relic %s for macOS…\n' "$release_tag"
    download "$archive_name"
    download "$archive_name.sha256"
    expected=$(/usr/bin/awk -v name="$archive_name" 'NF == 2 && $2 == name { print $1 }' "$temp/$archive_name.sha256")
    [[ "$expected" =~ ^[a-f0-9]{64}$ ]] || fail 'The release checksum file is invalid.'
    actual=$(/usr/bin/shasum -a 256 "$temp/$archive_name")
    actual=${actual%% *}
    [[ "$actual" == "$expected" ]] || fail 'Download checksum mismatch. Nothing was installed.'
    # Our release payload contains only regular files and directories. Reject links,
    # special entries, and unexpected roots before extracting any downloaded bytes.
    /usr/bin/tar -tzf "$temp/$archive_name" > "$temp/members"
    /usr/bin/tar -tvzf "$temp/$archive_name" > "$temp/types"
    /usr/bin/awk 'substr($0,1,1) != "-" && substr($0,1,1) != "d" { exit 1 }' "$temp/types" || fail 'The release archive contains links or special files.'
    while IFS= read -r member; do
        case "$member" in
            /*|*\\*|*//*|../*|*/../*|*/..|./*|*/./*|*/.) fail 'The release archive contains an unsafe path.' ;;
        esac
        case "$member" in
            Relic.app|Relic.app/*|skills|skills/|skills/relic|skills/relic/*|setup-macos.sh|LICENSE) ;;
            *) fail "Unexpected release archive member: $member" ;;
        esac
    done < "$temp/members"
    /bin/mkdir "$temp/payload"
    /usr/bin/tar -xzf "$temp/$archive_name" -C "$temp/payload"
    [[ -f "$temp/payload/setup-macos.sh" ]] || fail 'The release setup script is missing.'
    # Bash 3.2 treats an empty array as unset under nounset. All required
    # variables are validated above; disable nounset for the final optional args.
    set +u
    /bin/bash "$temp/payload/setup-macos.sh" --app "$temp/payload/Relic.app" \
        --skills "$temp/payload/skills/relic" "${setup_args[@]}"
)
main "$@"
