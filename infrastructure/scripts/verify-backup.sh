#!/bin/sh
# Checks that a backup made by backup.sh can really be restored. It loads the
# dump into a throwaway database with no network, and touches nothing else.
#
#   infrastructure/scripts/verify-backup.sh backups/momentum-<time>
set -eu

[ $# -eq 1 ] || {
    echo "usage: $0 <backup folder>" >&2
    exit 2
}
backup=$(CDPATH= cd -- "$1" && pwd)

(
    cd "$backup"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c SHA256SUMS
    else
        shasum -a 256 -c SHA256SUMS
    fi
)

work=$(mktemp -d)
container="momentum-verify-$$"
cleanup() {
    docker rm -f -v "$container" >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT

docker run -d --name "$container" --network none -e POSTGRES_HOST_AUTH_METHOD=trust postgres:18 >/dev/null
tries=0
# Over TCP, which answers only once the first-run setup has finished.
until docker exec "$container" pg_isready -q -h 127.0.0.1 -U postgres; do
    tries=$((tries + 1))
    [ "$tries" -lt 60 ] || {
        echo "The throwaway database did not start." >&2
        exit 1
    }
    sleep 1
done
docker exec "$container" createdb -U postgres momentum
docker exec -i "$container" pg_restore -U postgres -d momentum --no-owner --exit-on-error <"$backup/database.dump"

query() {
    docker exec "$container" psql -U postgres -d momentum -v ON_ERROR_STOP=1 -Atc "$1"
}

query "SELECT id FROM files UNION ALL SELECT id FROM attachments" >"$work/expected"
tar -tf "$backup/uploads.tar" | sed 's|.*/||' >"$work/present"
missing=0
while read -r id; do
    grep -qx "$id" "$work/present" || {
        echo "Missing upload: $id" >&2
        missing=$((missing + 1))
    }
done <"$work/expected"
[ "$missing" -eq 0 ] || {
    echo "$missing uploaded files are not in the backup." >&2
    exit 1
}

echo "Accounts: $(query "SELECT count(*) FROM users")"
echo "Journeys: $(query "SELECT count(*) FROM journeys")"
echo "Uploaded files: $(wc -l <"$work/expected" | tr -d ' ')"
echo "This backup restores."
