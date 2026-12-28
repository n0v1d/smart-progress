#!/bin/sh
# Replaces the Compose stack's data with a backup made by backup.sh.
#
#   infrastructure/scripts/restore.sh <backup folder> --yes
#
# Everything written since that backup is lost. The dump is loaded into a new
# database first, so a restore that fails leaves the current one as it was.
set -eu

usage() {
    echo "usage: $0 <backup folder> --yes" >&2
    echo "--yes confirms that the current data may be replaced." >&2
    exit 2
}
[ $# -eq 2 ] && [ "$2" = "--yes" ] || usage

backup=$(CDPATH= cd -- "$1" && pwd)
cd "$(dirname -- "$0")/../.."

(
    cd "$backup"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c SHA256SUMS
    else
        shasum -a 256 -c SHA256SUMS
    fi
)

failed() {
    status=$?
    [ "$status" -eq 0 ] && return
    echo "The restore did not finish, and the server may be stopped." >&2
    echo "Fix the error above and run it again, or start the server: docker compose up -d server" >&2
}
trap failed EXIT

sql() {
    docker compose exec -T db psql -U momentum -d postgres -v ON_ERROR_STOP=1 -qc "$1"
}

docker compose up -d --wait db
# Creates the server and its volume on a fresh machine, without starting it.
docker compose create server
docker compose stop server

sql "DROP DATABASE IF EXISTS momentum_restore WITH (FORCE)"
sql "CREATE DATABASE momentum_restore OWNER momentum"
docker compose exec -T db pg_restore -U momentum -d momentum_restore --exit-on-error <"$backup/database.dump"
sql "DROP DATABASE momentum WITH (FORCE)"
sql "ALTER DATABASE momentum_restore RENAME TO momentum"

docker compose cp - server:/data/uploads <"$backup/uploads.tar"

docker compose up -d --wait server
echo "Restored from $backup"
