#!/bin/sh
set -eu

fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
case "$(uname -s)/$(uname -m)" in
    Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
    Darwin/arm64) target=aarch64-apple-darwin ;;
    Darwin/x86_64) target=x86_64-apple-darwin ;;
    *) echo "Unsupported test platform" >&2; exit 1 ;;
esac

tag=vtest
archive="agyline-$tag-$target.tar.gz"
mkdir -p "$fixture/bin" "$fixture/dist"
cp target/release/agyline README.md LICENSE "$fixture/dist/"
tar -C "$fixture/dist" -czf "$fixture/$archive" .
if command -v sha256sum >/dev/null 2>&1; then
    digest=$(sha256sum < "$fixture/$archive")
else
    digest=$(shasum -a 256 < "$fixture/$archive")
fi
expected=$(printf '%s' "${digest%% *}" | tr 'a-f' 'A-F')
sums="$fixture/SHA256SUMS.txt"
printf '%s  %s\r\n' "$expected" "$archive" > "$sums"

cat > "$fixture/bin/curl" <<'MOCK'
#!/bin/sh
set -eu
base=https://github.com/TakiGuan/agyline/releases/download/vtest
case "$4" in
    "$base/$AGYLINE_TEST_ARCHIVE"|"$base/SHA256SUMS.txt") cp "$AGYLINE_TEST_FIXTURE/${4##*/}" "$6" ;;
    *) exit 1 ;;
esac
MOCK
chmod +x "$fixture/bin/curl"
sed "s/@RELEASE_TAG@/$tag/g" scripts/install.sh > "$fixture/install.sh"
profile="$fixture/test profile"
install_dir="$profile/bin dir"
install() {
    env HOME="$profile" AGYLINE_INSTALL_DIR="$install_dir" PATH="$fixture/bin:$PATH" \
        AGYLINE_TEST_FIXTURE="$fixture" AGYLINE_TEST_ARCHIVE="$archive" sh "$fixture/install.sh"
}

install
settings="$profile/.gemini/antigravity-cli/settings.json"
cp "$settings" "$fixture/installed.json"
install
cmp "$fixture/installed.json" "$settings"
for backup in "${settings}".agyline-*.bak; do
    [ ! -e "$backup" ] || { echo "Unexpected reinstall backup" >&2; exit 1; }
done
for invalid in duplicate missing malformed mismatch; do
    case "$invalid" in
        duplicate) printf '%s  %s\n' "$expected" "$archive" >> "$sums" ;;
        missing) : > "$sums" ;;
        malformed) printf 'bad  %s\n' "$archive" > "$sums" ;;
        mismatch) printf '%064d  %s\n' 0 "$archive" > "$sums" ;;
    esac
    if install; then echo "Accepted $invalid checksum" >&2; exit 1; fi
    cmp "$fixture/installed.json" "$settings"
    cmp "$fixture/dist/agyline" "$install_dir/agyline"
done
