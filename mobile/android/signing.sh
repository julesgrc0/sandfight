#!/usr/bin/env bash
set -euo pipefail

names=(SANDFIGHT_KEYSTORE_BASE64 SANDFIGHT_KEYSTORE_PASSWORD SANDFIGHT_KEY_ALIAS SANDFIGHT_KEY_PASSWORD)
missing=()
for name in "${names[@]}"; do
    [[ -n "${!name:-}" ]] || missing+=("$name")
done

if ((${#missing[@]} == ${#names[@]})); then
    echo "::warning::Secrets de signature Android absents : APK signé avec la clé de débogage du runner, une mise à jour par-dessus une version installée sera refusée par Android."
    exit 0
fi

if ((${#missing[@]} > 0)); then
    echo "::error::Signature Android incomplète, secrets manquants : ${missing[*]}"
    exit 1
fi

keystore="${RUNNER_TEMP:?}/sandfight.keystore"
umask 077
printf '%s' "$SANDFIGHT_KEYSTORE_BASE64" | base64 --decode >"$keystore"
echo "SANDFIGHT_KEYSTORE=$keystore" >>"${GITHUB_ENV:?}"
