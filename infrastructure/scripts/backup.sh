#!/bin/sh
# Backs up the database and the uploaded images of the Compose stack.
#
#   infrastructure/scripts/backup.sh [folder]        (default: ./backups)
#
# Each run makes one folder with database.dump, uploads.tar and SHA256SUMS.
# The newest backup of each of the last 7 days and 4 weeks is kept.
# The dump holds password hashes: keep backups private, and copy them to
# another disk or machine. A backup on the same disk is not a backup.
set -eu
umask 077

repo=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
mkdir -p "${1:-$repo/backups}"
destination=$(CDPATH= cd -- "${1:-$repo/backups}" && pwd)
cd "$repo"

checksum() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# The week is part of the name, so that pruning needs no date arithmetic.
name="momentum-$(date -u +%Y-%m-%dT%H%M%SZ_%G-W%V)"
partial="$destination/.$name.partial"
mkdir "$partial"
trap 'rm -rf "$partial"' EXIT

docker compose exec -T db pg_dump -U momentum -d momentum --format=custom >"$partial/database.dump"
# Fails on a truncated or unreadable dump.
docker compose exec -T db pg_restore --list <"$partial/database.dump" >/dev/null
docker compose cp server:/data/uploads/. - >"$partial/uploads.tar"
tar -tf "$partial/uploads.tar" >/dev/null
(cd "$partial" && checksum database.dump uploads.tar >SHA256SUMS)

mv "$partial" "$destination/$name"
trap - EXIT
echo "Backup written to $destination/$name"

# Newest first. A folder survives if it is the newest of a recent day or week.
days=""
weeks=""
day_count=0
week_count=0
for folder in $(cd "$destination" && ls -d momentum-????-??-??T??????Z_????-W?? | sort -r); do
    day=${folder#momentum-}
    day=${day%%T*}
    week=${folder##*_}
    keep=no
    case " $days " in
    *" $day "*) ;;
    *)
        days="$days $day"
        day_count=$((day_count + 1))
        if [ "$day_count" -le 7 ]; then keep=yes; fi
        ;;
    esac
    case " $weeks " in
    *" $week "*) ;;
    *)
        weeks="$weeks $week"
        week_count=$((week_count + 1))
        if [ "$week_count" -le 4 ]; then keep=yes; fi
        ;;
    esac
    if [ "$keep" = no ]; then
        rm -rf "${destination:?}/$folder"
        echo "Removed old backup $folder"
    fi
done
