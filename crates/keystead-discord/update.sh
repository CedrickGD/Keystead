#!/bin/sh
# Keystead Discord bot: load the newest image from the GitHub releases and
# restart the container. Meant for cron on the NAS, next to
# docker-compose.yml (which uses "image: keystead-discord:latest"):
#
#   */30 * * * * /volume1/docker/keystead-discord/update.sh >> /volume1/docker/keystead-discord/update.log 2>&1
#
# Needs curl, jq, sha256sum and docker. Does nothing when the newest
# release is already loaded. Uses no token: the releases are public.
set -eu
PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
cd "$(dirname "$0")"

REPO="${KEYSTEAD_REPO:-CedrickGD/Keystead}"
ASSET=keystead-discord-linux-amd64.tar.gz

# The newest release (betas included) that carries the image:
# "<tag> <download url> <sha256:… or empty>".
info=$(curl -fsS --max-time 30 -H "Accept: application/vnd.github+json" \
    "https://api.github.com/repos/$REPO/releases?per_page=20" |
    jq -r --arg a "$ASSET" '
        [.[] | select(.draft | not)
             | {tag: .tag_name, at: .published_at, asset: (.assets[] | select(.name == $a))}]
        | sort_by(.at) | last | select(. != null)
        | "\(.tag) \(.asset.browser_download_url) \(.asset.digest // "")"')
[ -n "$info" ] || exit 0
# shellcheck disable=SC2086
set -- $info
tag=$1
url=$2
digest=${3:-}

[ "$tag" != "$(cat .image-tag 2>/dev/null || true)" ] || exit 0
case "$url" in
"https://github.com/$REPO/releases/download/"*) ;;
*)
    echo "$(date -Is) unexpected download address, nothing loaded" >&2
    exit 1
    ;;
esac

tmp=$(mktemp .image.XXXXXX)
trap 'rm -f "$tmp"' EXIT
curl -fsSL --max-time 900 -o "$tmp" "$url"
if [ -n "$digest" ]; then
    echo "${digest#sha256:}  $tmp" | sha256sum -c - >/dev/null
fi
gunzip -c "$tmp" | docker load >/dev/null
docker compose up -d
echo "$tag" >.image-tag
docker image prune -f >/dev/null
echo "$(date -Is) updated to $tag"
