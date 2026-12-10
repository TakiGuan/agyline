#!/bin/sh
set -eu

install_agyline() (
    umask 077
    case "$(uname -s)/$(uname -m)" in
        Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
        Darwin/arm64) target=aarch64-apple-darwin ;;
        Darwin/x86_64) target=x86_64-apple-darwin ;;
        *) echo "Unsupported platform: $(uname -sm)" >&2; exit 1 ;;
    esac

    releases=https://github.com/TakiGuan/agyline/releases
    dir=${AGYLINE_INSTALL_DIR:-"$HOME/.antigravity"}
    mkdir -p "$dir"
    tmp=$(mktemp -d "$dir/.agyline-install.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM
    # 发布流程将此占位符替换为对应标签。
    tag='@RELEASE_TAG@'
    case "$tag" in @*) echo "Run the installer attached to a GitHub Release." >&2; exit 1 ;; esac
    base="$releases/download/$tag"
    archive="agyline-$tag-$target.tar.gz"
    fetch() { curl --proto '=https' -fsSL "$1" -o "$2"; }
    fetch "$base/SHA256SUMS.txt" "$tmp/sums"
    fetch "$base/$archive" "$tmp/$archive"
    expected=$(awk -v f="$archive" '{sub(/\r$/, "")} $2 == f {print $1}' "$tmp/sums")
    case "$expected" in
        *[!0-9A-Fa-f]*|'') echo "Missing, ambiguous or invalid checksum for $archive" >&2; exit 1 ;;
    esac
    if [ "${#expected}" -ne 64 ]; then echo "Invalid checksum length for $archive" >&2; exit 1; fi
    if command -v sha256sum >/dev/null 2>&1; then
        digest=$(sha256sum < "$tmp/$archive")
    elif command -v shasum >/dev/null 2>&1; then
        digest=$(shasum -a 256 < "$tmp/$archive")
    else
        echo "Missing sha256sum or shasum" >&2; exit 1
    fi
    expected=$(printf '%s' "$expected" | tr 'A-F' 'a-f')
    actual=$(printf '%s' "${digest%% *}" | tr 'A-F' 'a-f')
    if [ "$actual" != "$expected" ]; then echo "SHA256 mismatch: $archive" >&2; exit 1; fi
    tar -xzf "$tmp/$archive" -C "$tmp" ./agyline
    chmod 755 "$tmp/agyline"
    "$tmp/agyline" --version
    exe="$dir/agyline"
    if [ -d "$exe" ]; then echo "Expected a file: $exe" >&2; exit 1; fi
    if ! cmp -s "$tmp/agyline" "$exe"; then mv -f "$tmp/agyline" "$exe"; fi
    "$exe" --configure
    echo "Installation complete. Reopen agy."
)
install_agyline
