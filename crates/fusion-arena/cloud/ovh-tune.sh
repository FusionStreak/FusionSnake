#!/usr/bin/env bash
# Runs a fusion-arena tuning job on a fresh OVHcloud Public Cloud instance,
# uploads the results to an S3-compatible bucket, then deletes the instance.
#
# Don't run this by hand. `launch.sh` prepends your settings from
# `ovh-tune.env` and passes the result to the instance as user-data, which
# cloud-init runs once as root on first boot. See README.md in this directory.
#
# Stopping early: `openstack server set --property stop=1 <name>`. Within about
# a minute the instance ends the current step, uploads what it has (a stopped
# `tune` still leaves the latest best.json) and deletes itself.
#
# Shutdown rules:
#   - Results uploaded: the instance deletes itself, which stops billing.
#   - Upload failed: the instance only powers off, so the disk and results are
#     kept. OVH still bills a powered-off instance, so recover the results and
#     delete it yourself.
set -euo pipefail

# ---- Settings (overridden by ovh-tune.env) ---------------------------------
# `${VAR=default}` only fills in unset variables, so an explicit empty value
# (e.g. MATCH_ARGS="" to skip the match) is kept. `:=` would replace it.
: "${REPO_URL:=https://github.com/FusionStreak/FusionSnake.git}"
: "${REPO_REF:=main}"
: "${RUN_NAME:=tune-$(date -u +%Y%m%dT%H%M%SZ)}"
: "${TUNE_ARGS=--generations 40 --evaluations 2000 --seeds 4}"
: "${MATCH_ARGS=--evaluations 5000 --seeds 100 --base-seed 800000000}"
: "${PROMOTE:=0}"
: "${PROMOTE_ARGS=}"
: "${SNAKE_URL:=}"
: "${SNAKE_API_KEY:=}"
: "${HC_PING_URL:=}"
: "${S3_ENDPOINT:=https://s3.bhs.io.cloud.ovh.net}"
: "${S3_REGION:=bhs}"
: "${S3_BUCKET:?S3_BUCKET must be set}"
: "${S3_ACCESS_KEY:?S3_ACCESS_KEY must be set}"
: "${S3_SECRET_KEY:?S3_SECRET_KEY must be set}"
: "${SELF_DELETE:=1}"
# OpenStack credentials (from the OVH openrc file) used for self-deletion.
: "${OS_AUTH_URL:=https://auth.cloud.ovh.net/v3}"
: "${OS_IDENTITY_API_VERSION:=3}"
: "${OS_USER_DOMAIN_NAME:=Default}"
: "${OS_PROJECT_DOMAIN_NAME:=Default}"
: "${OS_REGION_NAME:=BHS5}"
# OVH openrc files call the project ID OS_TENANT_ID (the old Keystone name).
: "${OS_PROJECT_ID:=${OS_TENANT_ID:-}}"
: "${OS_USERNAME:=}"
: "${OS_PASSWORD:=}"
export OS_AUTH_URL OS_IDENTITY_API_VERSION OS_USER_DOMAIN_NAME \
    OS_PROJECT_DOMAIN_NAME OS_REGION_NAME OS_PROJECT_ID OS_USERNAME OS_PASSWORD

# ---- Paths ------------------------------------------------------------------
export HOME=/root # cloud-init doesn't always set it
WORK=/root/fusion
REPO="$WORK/FusionSnake"
RUN="$WORK/runs/$RUN_NAME"
LOG="$WORK/run.log"
ARCHIVE="$WORK/$RUN_NAME.tar.gz"
BIN="$REPO/target/release/fusion-arena"
mkdir -p "$RUN"
exec > >(tee -a "$LOG") 2>&1

STOP_FLAG="$WORK/stop-requested"
WATCH_PID=
PROMOTE_RESULT=skipped

# Starts a step. Ends the job instead if a stop was requested, which covers
# stops that arrive between steps. The watcher runs in a subshell, so it reads
# the stage from a file.
stage() {
    [[ -e $STOP_FLAG ]] && exit 1
    STAGE=$1
    echo "$1" >"$WORK/stage"
}
stage setup

# ---- healthchecks.io --------------------------------------------------------
# hc SUFFIX [BODY_FILE]: pings HC_PING_URL + SUFFIX. Never fails the run.
hc() {
    [[ -n $HC_PING_URL ]] || return 0
    local args=(-fsS -m 15 --retry 5 -o /dev/null)
    [[ -n ${2:-} ]] && args+=(--data-binary "@$2")
    curl "${args[@]}" "$HC_PING_URL$1" || true
}

# Runs in the background for the whole job:
#   - every 30 s, checks the instance metadata for `stop=1` and, if set, kills
#     the running build or arena command so the job finishes early;
#   - every 10 minutes, posts the stage and latest tuner line to healthchecks.io.
#     `/log` shows in the check's event list without changing its status.
watcher() {
    local beat="$WORK/heartbeat.txt" ticks=0 stop
    while sleep 30; do
        stop=$(curl -fsS -m 10 http://169.254.169.254/openstack/latest/meta_data.json |
            jq -r '.meta.stop // empty' 2>/dev/null) || stop=
        if [[ $stop == 1 && ! -e $STOP_FLAG ]]; then
            touch "$STOP_FLAG"
            echo "=== Stop requested through instance metadata ==="
            pkill -f "^$BIN " || true
            pkill -x cargo || true
        fi
        if ((++ticks % 20 == 0)); then
            { echo "stage: $(cat "$WORK/stage")"; tail -n 1 "$RUN/tune.log" 2>/dev/null; } >"$beat"
            hc /log "$beat"
        fi
    done
}

# ---- Finish: always runs, on success or failure -----------------------------
upload() {
    curl -fsS --retry 5 --aws-sigv4 "aws:amz:${S3_REGION}:s3" \
        --user "${S3_ACCESS_KEY}:${S3_SECRET_KEY}" \
        -T "$ARCHIVE" "${S3_ENDPOINT}/${S3_BUCKET}/${RUN_NAME}.tar.gz"
}

delete_self() {
    local id
    id=$(curl -fsS -m 10 http://169.254.169.254/openstack/latest/meta_data.json | jq -r .uuid)
    [[ -n $id && $id != null ]] || return 1
    echo "Deleting instance $id"
    openstack server delete "$id"
}

finish() {
    local status=$?
    set +e
    trap - EXIT
    [[ -n $WATCH_PID ]] && kill "$WATCH_PID" 2>/dev/null

    local stopped=0
    [[ -e $STOP_FLAG ]] && stopped=1
    echo "=== Finished stage '$STAGE' with exit status $status (stopped on request: $stopped) ==="
    tar czf "$ARCHIVE" -C "$WORK" "runs/$RUN_NAME" run.log

    local uploaded=0
    if upload; then
        uploaded=1
        echo "Uploaded s3://${S3_BUCKET}/${RUN_NAME}.tar.gz"
    else
        echo "Upload failed. Results stay on this instance at $ARCHIVE"
    fi

    # The final ping carries best.json, so the result survives even if the
    # upload failed and the instance is lost.
    local summary="$WORK/summary.txt"
    {
        echo "run: $RUN_NAME"
        echo "stage: $STAGE, exit status: $status"
        ((stopped)) && echo "STOPPED ON REQUEST during '$STAGE'"
        echo "uploaded: $uploaded (s3://${S3_BUCKET}/${RUN_NAME}.tar.gz)"
        echo "promote: $PROMOTE_RESULT"
        echo
        echo "--- best.json ---"
        cat "$RUN/best.json" 2>/dev/null || echo "(none)"
        echo
        echo "--- match ---"
        tail -n 20 "$RUN/match.log" 2>/dev/null
        echo "--- tune (last 15 lines) ---"
        tail -n 15 "$RUN/tune.log" 2>/dev/null
        echo "--- run.log (last 30 lines) ---"
        tail -n 30 "$LOG"
    } >"$summary"

    # A requested stop is not a failure, so it reports success when the upload
    # worked. The summary says it was stopped.
    if (((status == 0 || stopped) && uploaded == 1)); then
        hc "" "$summary"
    else
        hc /fail "$summary"
    fi

    if ((uploaded == 1 && SELF_DELETE == 1)) && delete_self; then
        exit "$status" # the instance is gone within seconds
    fi
    echo "Not deleted. Powering off; the instance is still billed until you delete it."
    poweroff
}
trap finish EXIT
trap 'exit 130' INT TERM

hc /start

# ---- Install ----------------------------------------------------------------
stage install
export DEBIAN_FRONTEND=noninteractive
# The instance only lives for this job. Stop Ubuntu's background upgrades so
# they don't compete for CPU or restart services (cloud-init included) mid-run,
# and stop needrestart from restarting services after our own install.
systemctl disable --now apt-daily.timer apt-daily-upgrade.timer unattended-upgrades.service || true
export NEEDRESTART_MODE=l
apt_opts=(-yq --no-install-recommends -o DPkg::Lock::Timeout=300)
apt-get update -q
apt-get install "${apt_opts[@]}" build-essential git curl jq ca-certificates python3-openstackclient
curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
# shellcheck source=/dev/null
source "$HOME/.cargo/env"
watcher &
WATCH_PID=$!

# ---- Build ------------------------------------------------------------------
stage build
git clone --depth 1 --branch "$REPO_REF" "$REPO_URL" "$REPO"
git -C "$REPO" rev-parse HEAD >"$RUN/commit.txt"
# rustup finds rust-toolchain.toml from the current directory, not from
# --manifest-path, so build from inside the repo to get the pinned compiler.
cd "$REPO"
cargo build --release --locked -p fusion-arena

# ---- Starting params --------------------------------------------------------
stage champion
start=() opponent=() champion=()
if [[ -n $SNAKE_URL ]]; then
    curl -fsS -H "X-API-Key: $SNAKE_API_KEY" "$SNAKE_URL/standard/config" -o "$RUN/champion.json"
    start=(--start "$RUN/champion.json")
    opponent=(--b-params "$RUN/champion.json")
    champion=(--champion "$RUN/champion.json")
    echo "Starting from the live params"
else
    echo "SNAKE_URL not set: starting from the engine defaults"
fi

# ---- Tune -------------------------------------------------------------------
stage tune
threads=$(nproc)
read -ra tune_args <<<"$TUNE_ARGS"
"$BIN" tune --out "$RUN" --threads "$threads" \
    "${start[@]}" "${tune_args[@]}" | tee "$RUN/tune.log"

# ---- Quick check on new seeds -----------------------------------------------
if [[ -n $MATCH_ARGS ]]; then
    stage match
    read -ra match_args <<<"$MATCH_ARGS"
    "$BIN" match --threads "$threads" --a-params "$RUN/best.json" \
        "${opponent[@]}" "${match_args[@]}" | tee "$RUN/match.log"
fi

# ---- Optional promotion test ------------------------------------------------
if [[ $PROMOTE == 1 ]]; then
    stage promote
    read -ra promote_args <<<"$PROMOTE_ARGS"
    # A rejected or inconclusive candidate exits non-zero. That is a result,
    # not a failed run.
    if "$BIN" promote --threads "$threads" --candidate "$RUN/best.json" \
        "${champion[@]}" --out "$RUN/promoted.json" \
        "${promote_args[@]}" | tee "$RUN/promote.log"; then
        PROMOTE_RESULT=promoted
    elif [[ -e $STOP_FLAG ]]; then
        PROMOTE_RESULT="stopped on request"
    else
        PROMOTE_RESULT="not promoted (see promote.log)"
    fi
fi

stage finished
