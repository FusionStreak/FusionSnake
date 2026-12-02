#!/usr/bin/env bash
# Starts a cloud tuning run on OVHcloud. See README.md in this directory.
#
# Usage: launch.sh [instance-name]
#
# Builds user-data from ovh-tune.env plus ovh-tune.sh. If the `openstack` CLI
# is installed, creates the instance with it. Otherwise writes the user-data
# to a file for pasting into the control panel's post-installation script box.
set -euo pipefail

dir=$(cd "$(dirname "$0")" && pwd)
env_file=${ENV_FILE:-$dir/ovh-tune.env}
name=${1:-fusion-tune-$(date -u +%Y%m%d-%H%M)}

if [[ ! -f $env_file ]]; then
    echo "Missing $env_file. Copy ovh-tune.env.example to ovh-tune.env and fill it in." >&2
    exit 1
fi

set -a
# shellcheck source=/dev/null
source "$env_file"
set +a
# OVH openrc files call the project ID OS_TENANT_ID (the old Keystone name).
export OS_PROJECT_ID=${OS_PROJECT_ID:-${OS_TENANT_ID:-}}
for var in S3_BUCKET S3_ACCESS_KEY S3_SECRET_KEY; do
    [[ -n ${!var:-} ]] || { echo "$var is empty in $env_file" >&2; exit 1; }
done
if [[ ${SELF_DELETE:-1} == 1 && ( -z ${OS_PASSWORD:-} || -z $OS_PROJECT_ID ) ]]; then
    echo "SELF_DELETE=1 needs OS_USERNAME, OS_PASSWORD and OS_PROJECT_ID (or OS_TENANT_ID) in $env_file" >&2
    exit 1
fi

# Check the bucket from here first: a wrong endpoint, region or key would
# otherwise only show up after the whole run.
umask 077
check=$(mktemp)
date -u +%FT%TZ >"$check" # a real file, so curl sends a Content-Length
if ! curl -fsS --aws-sigv4 "aws:amz:${S3_REGION:-bhs}:s3" \
    --user "$S3_ACCESS_KEY:$S3_SECRET_KEY" -T "$check" \
    "${S3_ENDPOINT:-https://s3.bhs.io.cloud.ovh.net}/$S3_BUCKET/launch-check.txt"; then
    rm -f "$check"
    echo "Test upload to s3://$S3_BUCKET failed. Check S3_ENDPOINT, S3_REGION and the keys." >&2
    exit 1
fi
rm -f "$check"
echo "S3 test upload OK (wrote launch-check.txt)"

user_data=$(mktemp "${TMPDIR:-/tmp}/fusion-tune-user-data.XXXXXX")
{
    echo '#!/usr/bin/env bash'
    cat "$env_file"
    echo
    tail -n +2 "$dir/ovh-tune.sh"
} >"$user_data"

# OpenStack rejects user-data over 64 KiB.
if (($(wc -c <"$user_data") > 65535)); then
    echo "user-data is over 64 KiB" >&2
    exit 1
fi

if ! command -v openstack >/dev/null; then
    echo "openstack CLI not found. Paste this file into the post-installation"
    echo "script box when creating the instance, then delete it (it holds secrets):"
    echo "  $user_data"
    exit 0
fi
trap 'rm -f "$user_data"' EXIT

key_args=()
[[ -n ${LAUNCH_KEY:-} ]] && key_args=(--key-name "$LAUNCH_KEY")

openstack server create \
    --flavor "${LAUNCH_FLAVOR:-c3-32}" \
    --image "${LAUNCH_IMAGE:-Ubuntu 24.04}" \
    --network "${LAUNCH_NETWORK:-Ext-Net}" \
    --user-data "$user_data" \
    "${key_args[@]}" \
    "$name"

echo
echo "Started $name in $OS_REGION_NAME. Results will appear in s3://$S3_BUCKET/."
