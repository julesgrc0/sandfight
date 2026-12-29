#!/usr/bin/env bash

cd "$(dirname "$0")/.." || exit 0

BUDGET=${SANDFIGHT_CLOUD_BUDGET:-240}
STARTED=$SECONDS
LOGS=$(mktemp -d)
PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"

remaining() {
	echo $((BUDGET - (SECONDS - STARTED)))
}

step() {
	local name=$1 left began log
	shift
	left=$(remaining)
	if ((left <= 0)); then
		echo "cloud.sh : $name : sauté, budget épuisé"
		return 1
	fi
	began=$SECONDS
	log="$LOGS/${name// /-}.log"
	if timeout --kill-after=5 "$left" "$@" >"$log" 2>&1; then
		echo "cloud.sh : $name : ok en $((SECONDS - began)) s"
	else
		echo "cloud.sh : $name : échec après $((SECONDS - began)) s (journal : $log)"
		tail -n 5 "$log"
		return 1
	fi
}

install_emsdk() {
	local version
	if [[ -f "$HOME/emsdk/.emscripten" && -x "$HOME/emsdk/upstream/emscripten/emcc" ]]; then
		echo "cloud.sh : emsdk : déjà installé"
		return 0
	fi
	version=$(awk '/default:/ { gsub(/"/, "", $2); print $2; exit }' .github/actions/emsdk/action.yml)
	if [[ -z $version ]]; then
		echo "cloud.sh : emsdk : version introuvable dans .github/actions/emsdk/action.yml"
		return 1
	fi
	step "emsdk" bash -c '
		{ [ -f "$HOME/emsdk/emsdk" ] || git clone --depth 1 https://github.com/emscripten-core/emsdk.git "$HOME/emsdk"; } &&
			"$HOME/emsdk/emsdk" install "$1" &&
			"$HOME/emsdk/emsdk" activate "$1"
	' emsdk "$version"
}

install_emsdk &
emsdk=$!
step "bun install" bun install --cwd web --frozen-lockfile &
site=$!

step "cargo fetch" cargo fetch --locked
wait "$site"
step "cargo xtask ci" env -u CI SANDFIGHT_RESIDENT=non cargo xtask ci
wait "$emsdk"
step "cargo xtask web" cargo xtask web

wait
echo "cloud.sh : terminé en $((SECONDS - STARTED)) s sur $BUDGET s"
exit 0
