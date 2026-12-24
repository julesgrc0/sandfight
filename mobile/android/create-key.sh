#!/usr/bin/env bash
set -euo pipefail
umask 077

repository="julesgrc0/sandfight"
backup_name="sandfight-cle"
key_alias="sandfight"
workdir="$HOME/.sandfight-key"
keystore="$workdir/sandfight-prive.keystore"
password_file="$workdir/password"
secrets=(SANDFIGHT_KEYSTORE_BASE64 SANDFIGHT_KEYSTORE_PASSWORD SANDFIGHT_KEY_ALIAS SANDFIGHT_KEY_PASSWORD)

fail() {
    echo "Erreur : $1" >&2
    exit 1
}

install_missing_tools() {
    local missing=()
    local tool
    for tool in gh openssl; do
        command -v "$tool" >/dev/null || missing+=("$tool")
    done
    if ((${#missing[@]} > 0)); then
        sudo apt-get update -q
        sudo apt-get install -y -q "${missing[@]}"
    fi
}

sign_in() {
    unset GITHUB_TOKEN GH_TOKEN
    if ! gh auth status --hostname github.com >/dev/null 2>&1; then
        echo "Connexion à GitHub : note le code affiché, puis ouvre https://github.com/login/device"
        gh auth login --hostname github.com --git-protocol https --web --scopes repo
    fi
}

stop_if_already_done() {
    local existing
    local name
    existing="$(gh secret list --repo "$repository")" || fail "impossible de lire les secrets de $repository"
    for name in "${secrets[@]}"; do
        grep -q "^$name[[:space:]]" <<<"$existing" || return 0
    done
    if [[ ! -f "$password_file" ]]; then
        echo "Les quatre secrets existent déjà : rien à faire."
        exit 0
    fi
}

create_key() {
    if [[ -f "$keystore" && -f "$password_file" ]]; then
        return
    fi
    if gh api "repos/$owner/$backup_name/contents/$(basename "$keystore")" >/dev/null 2>&1; then
        fail "une clé est déjà sauvegardée dans $owner/$backup_name, elle n'est pas remplacée"
    fi
    mkdir -p "$workdir"
    openssl rand -hex 12 >"$password_file"
    KEY_PASSWORD="$(<"$password_file")"
    export KEY_PASSWORD
    openssl req -x509 -newkey rsa:4096 -sha256 -days 10000 -subj "/CN=Sand Fight" \
        -keyout "$workdir/key.pem" -out "$workdir/certificate.pem" -passout env:KEY_PASSWORD 2>/dev/null
    openssl pkcs12 -export -name "$key_alias" -inkey "$workdir/key.pem" -in "$workdir/certificate.pem" \
        -out "$keystore.part" -passin env:KEY_PASSWORD -passout env:KEY_PASSWORD
    rm "$workdir/key.pem" "$workdir/certificate.pem"
    mv "$keystore.part" "$keystore"
}

back_up_key() {
    local backup="$owner/$backup_name"
    local path
    path="repos/$backup/contents/$(basename "$keystore")"
    gh api "repos/$backup" >/dev/null 2>&1 || gh repo create "$backup" --private >/dev/null
    [[ "$(gh api "repos/$backup" --jq .private)" == "true" ]] || fail "$backup n'est pas privé, la clé n'y est pas envoyée"
    if ! gh api "$path" >/dev/null 2>&1; then
        gh api -X PUT "$path" -f message="Sauvegarde de la clé Android" -f content="$(base64 <"$keystore" | tr -d '\n')" >/dev/null
    fi
}

store_secrets() {
    base64 <"$keystore" | tr -d '\n' | gh secret set SANDFIGHT_KEYSTORE_BASE64 --repo "$repository"
    tr -d '\n' <"$password_file" | gh secret set SANDFIGHT_KEYSTORE_PASSWORD --repo "$repository"
    printf '%s' "$key_alias" | gh secret set SANDFIGHT_KEY_ALIAS --repo "$repository"
    tr -d '\n' <"$password_file" | gh secret set SANDFIGHT_KEY_PASSWORD --repo "$repository"
}

install_missing_tools
sign_in
owner="$(gh api user --jq .login)"
stop_if_already_done
create_key
back_up_key
store_secrets

echo
echo "Terminé. La clé est sauvegardée dans le dépôt privé https://github.com/$owner/$backup_name"
echo "Mot de passe à enregistrer dans ton gestionnaire de mots de passe :"
echo
echo "    $(<"$password_file")"
echo
read -r -p "Appuie sur Entrée quand il est enregistré : "
rm -rf "$workdir"
