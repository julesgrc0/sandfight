#!/usr/bin/env bash
set -euo pipefail

if [[ -z "${SANDFIGHT_KEYSTORE_BASE64:-}" || -z "${SANDFIGHT_KEYSTORE_PASSWORD:-}" ||
    -z "${SANDFIGHT_KEY_ALIAS:-}" || -z "${SANDFIGHT_KEY_PASSWORD:-}" ]]; then
    echo "::warning::Secrets de signature Android absents ou incomplets : APK signé avec la clé de débogage du runner, une mise à jour par-dessus une version installée sera refusée par Android."
    exit 0
fi

keystore="${RUNNER_TEMP:?}/sandfight.keystore"
umask 077
printf '%s' "$SANDFIGHT_KEYSTORE_BASE64" | base64 --decode >"$keystore"
echo "SANDFIGHT_KEYSTORE=$keystore" >>"${GITHUB_ENV:?}"
