#!/bin/sh
# Proves that backups work: fills a throwaway server, backs it up, destroys it,
# restores onto empty volumes and checks the data came back. It runs beside a
# real installation without touching it. Needs curl and python3.
#
#   infrastructure/scripts/test-restore.sh
set -eu

cd "$(dirname -- "$0")/../.."
export COMPOSE_PROJECT_NAME="momentum-restore-test"
export MOMENTUM_PORT="${MOMENTUM_TEST_PORT:-8097}"
export POSTGRES_PASSWORD="throwaway-$$-$(date +%s)"
export BOOTSTRAP_TOKEN="throwaway-setup-code-$$"
export REGISTRATION_ENABLED=false
base="http://127.0.0.1:$MOMENTUM_PORT/api/v1"

work=$(mktemp -d)
cleanup() {
    docker compose down --volumes --rmi local >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT

# Reads one field from the JSON on standard input.
field() {
    python3 -I -c 'import json, sys
value = json.load(sys.stdin)
for part in sys.argv[1].split("."):
    value = value[int(part)] if isinstance(value, list) else value[part]
print(value)' "$1"
}

# POST with a token and an operation key.
post() {
    curl --fail-with-body -sS -X POST "$base$1" \
        -H "Authorization: Bearer $token" -H "Content-Type: application/json" \
        -H "Idempotency-Key: $(python3 -I -c 'import uuid; print(uuid.uuid4())')" -d "$2"
}

device='"device":{"name":"Restore test","platform":"linux","app_version":"0.1.0"}'
password="a long throwaway password"

echo "Starting a throwaway server..."
docker compose up -d --build --wait >/dev/null 2>&1 || docker compose up -d --build --wait

token=$(curl --fail-with-body -sS "$base/auth/bootstrap" -H "Content-Type: application/json" \
    -d "{\"setup_code\":\"$BOOTSTRAP_TOKEN\",\"email\":\"restore@example.com\",\"password\":\"$password\",\"display_name\":\"Restore test\",$device}" |
    field access_token)
# The smallest thing the server accepts as a PNG.
image="iVBORw0KGgo="
cover=$(post /files "{\"content_type\":\"image/png\",\"data\":\"$image\"}" | field id)
post /journeys "{\"method\":\"count\",\"status\":\"active\",\"details\":{\"name\":\"Survives a restore\",\"icon\":\"book\",\"accent\":\"teal\",\"priority\":\"normal\",\"unit_label\":\"pages\",\"start_value\":\"0\",\"target_value\":\"10\",\"cover_file_id\":\"$cover\"}}" >/dev/null

infrastructure/scripts/backup.sh "$work/backups"
folder=$(ls -d "$work/backups"/momentum-*)
infrastructure/scripts/verify-backup.sh "$folder"

# And the check must notice a backup that lost its uploads.
cp -r "$folder" "$work/damaged"
mkdir "$work/empty"
tar -cf "$work/damaged/uploads.tar" -C "$work/empty" .
(cd "$work/damaged" && { sha256sum database.dump uploads.tar 2>/dev/null || shasum -a 256 database.dump uploads.tar; } >SHA256SUMS)
if infrastructure/scripts/verify-backup.sh "$work/damaged" >/dev/null 2>&1; then
    echo "The check accepted a backup with no uploads." >&2
    exit 1
fi

echo "Destroying the server and its data..."
docker compose down --volumes >/dev/null 2>&1
infrastructure/scripts/restore.sh "$folder" --yes

token=$(curl --fail-with-body -sS "$base/auth/login" -H "Content-Type: application/json" \
    -d "{\"email\":\"restore@example.com\",\"password\":\"$password\",$device}" | field access_token)
get() {
    curl --fail-with-body -sS "$base$1" -H "Authorization: Bearer $token"
}
name=$(get /journeys | field items.0.name)
[ "$name" = "Survives a restore" ] || {
    echo "The journey did not come back: $name" >&2
    exit 1
}
[ "$(get "/files/$cover" | field data)" = "$image" ] || {
    echo "The cover image did not come back." >&2
    exit 1
}
echo "Restore verified: the account, the journey and its image came back."
