#!/bin/sh
# Installs the Graft compiler for the current user. No administrator rights are needed, and
# nothing but the folder below is written to.
#
#   curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
#
# GRAFT_INSTALL_DIR  where graft goes, by default $HOME/.local/bin
# GRAFT_BASE_URL     where the files of a release are, as an address or a folder
set -eu

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

fetch() { # file of the release, where to put it
    if [ -d "$base" ]; then
        cp "$base/$1" "$2"
    elif command -v curl >/dev/null 2>&1; then
        curl -fsSL -o "$2" "${base%/}/$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "${base%/}/$1"
    else
        fail 'curl or wget is needed to download'
    fi || fail "cannot get $1 from $base"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        fail 'sha256sum or shasum is needed to check the download'
    fi
}

# A function that is called at the end, so that half a download of this script does nothing.
main() {
    base=${GRAFT_BASE_URL:-https://github.com/tranhoangtu-it/graft-lang/releases/latest/download}
    dir=${GRAFT_INSTALL_DIR:-$HOME/.local/bin}
    name=graft-linux-x86_64.tar.gz

    case "$(uname -s) $(uname -m)" in
        'Linux x86_64' | 'Linux amd64') ;;
        *) fail "there is no release for $(uname -s) on $(uname -m); Graft runs on Windows and Linux with an x86-64 processor" ;;
    esac

    temp=$(mktemp -d)
    trap 'rm -rf "$temp"' EXIT

    fetch "$name" "$temp/$name"
    fetch SHA256SUMS "$temp/SHA256SUMS"

    want=$(tr -d '\r' <"$temp/SHA256SUMS" | awk -v name="$name" '$2 == name || $2 == "*" name { print $1 }')
    [ -n "$want" ] || fail "SHA256SUMS has no line for $name, so nothing was installed"
    got=$(sha256_of "$temp/$name")
    [ "$got" = "$want" ] ||
        fail "the checksum of $name is $got and SHA256SUMS says $want; nothing was installed"

    tar -xzf "$temp/$name" -C "$temp"
    mkdir -p "$dir"
    # Moved into place, since a running program can be replaced but not written over.
    cp "$temp/graft/graft" "$dir/graft.new"
    chmod 755 "$dir/graft.new"
    mv -f "$dir/graft.new" "$dir/graft"

    printf 'installed %s in %s\n' "$("$dir/graft" --version)" "$dir"
    case ":$PATH:" in
        *":$dir:"*) ;;
        *)
            printf '\nThe folder is not on your PATH. Add this line to the profile of your shell:\n'
            printf '  export PATH="%s:$PATH"\n' "$dir"
            ;;
    esac
}

main
