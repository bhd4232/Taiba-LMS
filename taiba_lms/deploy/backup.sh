#!/bin/sh
# Nightly backup of the database and the uploaded pictures.
#   crontab -u taiba:  30 2 * * * /srv/taiba-lms/deploy/backup.sh
# Keeps 14 days. Copy /srv/taiba-backups to another machine as well: a backup
# on the same disk does not survive losing the disk.
set -eu

APP=/srv/taiba-lms
OUT=/srv/taiba-backups
DAY=$(date +%F)

. /etc/taiba-lms.env
umask 077
mkdir -p "$OUT"

pg_dump --format=custom --file="$OUT/db-$DAY.dump" "$DATABASE_URL"
tar -czf "$OUT/uploads-$DAY.tar.gz" -C "$APP" uploads

find "$OUT" -type f -mtime +14 -delete
