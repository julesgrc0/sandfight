#!/usr/bin/env bash
set -euo pipefail

names=(SANDFIGHT_KEYSTORE_BASE64 SANDFIGHT_KEYSTORE_PASSWORD SANDFIGHT_KEY_ALIAS SANDFIGHT_KEY_PASSWORD)
missing=()
for name in "${names[@]}"; do
    [[ -n "${!name:-}" ]] || missing+=("$name")
done

if ((${#missing[@]} == ${#names[@]})); then
    echo "::notice::Secrets de signature Android absents : APK signé avec la clé publique du dépôt."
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
