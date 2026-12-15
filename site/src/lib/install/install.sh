#!/bin/sh
set -eu

REPO="__REPO__"
HOME_DIR="${SANDFIGHT_HOME:-$HOME/.local/share/sandfight}"
BIN_DIR="$HOME/.local/bin"

fail() {
	printf 'Erreur : %s\n' "$1" >&2
	exit 1
}

case "$(uname -s)" in
	Darwin) os=macos ;;
	Linux) os=linux ;;
	*) fail "système non pris en charge : $(uname -s)" ;;
esac

case "$(uname -m)" in
	arm64 | aarch64) arch=arm64 ;;
	x86_64 | amd64) arch=x64 ;;
	*) fail "architecture non prise en charge : $(uname -m)" ;;
esac

if [ -n "${SANDFIGHT_VERSION:-}" ]; then
	base="https://github.com/$REPO/releases/download/$SANDFIGHT_VERSION"
else
	base="https://github.com/$REPO/releases/latest/download"
fi

archive="sandfight-$os-$arch.tar.gz"
url="$base/$archive"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

printf 'Téléchargement de %s\n' "$url"
if command -v curl >/dev/null 2>&1; then
	curl -fsSL "$url" -o "$tmp/$archive" || fail "téléchargement impossible : $url"
elif command -v wget >/dev/null 2>&1; then
	wget -q "$url" -O "$tmp/$archive" || fail "téléchargement impossible : $url"
else
	fail "curl ou wget est nécessaire"
fi

mkdir -p "$tmp/extract" "$HOME_DIR" "$BIN_DIR"
tar -xzf "$tmp/$archive" -C "$tmp/extract"
for item in sandfight README.md CREDITS.md; do
	[ -f "$tmp/extract/$item" ] || continue
	cp -f "$tmp/extract/$item" "$HOME_DIR/$item"
done
[ -f "$HOME_DIR/sandfight" ] || fail "archive invalide : sandfight est absent"
chmod +x "$HOME_DIR/sandfight"
ln -sf "$HOME_DIR/sandfight" "$BIN_DIR/sandfight"

printf 'Sand Fight est installé dans %s\n' "$HOME_DIR"
printf 'Lancez le jeu avec la commande : sandfight\n'

case ":$PATH:" in
	*":$BIN_DIR:"*) ;;
	*) printf "Attention : %s n'est pas dans votre PATH. Ajoutez-le pour lancer sandfight depuis un terminal.\n" "$BIN_DIR" ;;
esac
