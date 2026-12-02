# Tuning on OVHcloud

These scripts run a `tune` job on a temporary OVHcloud Public Cloud instance, so it doesn't tie up your own machine. The instance builds the arena, runs `tune` and then `match` (and optionally `promote`), uploads the results to an S3-compatible bucket, and deletes itself.

| File | Runs on | Purpose |
| --- | --- | --- |
| `ovh-tune.env.example` | — | Settings template. Copy to `ovh-tune.env`, which is git-ignored |
| `launch.sh` | Your machine | Builds the instance's user-data from your settings and creates the instance |
| `ovh-tune.sh` | The instance | Installs Rust, builds, tunes, uploads, pings healthchecks.io, deletes the instance |

## One-time setup

1. **Public Cloud project.** Create a project just for tuning, because the credentials below can delete any instance in it.
2. **OpenStack user.** Under *Users & Roles*, add a user with the **Compute Operator** role and download its openrc file for region `BHS5`. Copy the `OS_*` values into `ovh-tune.env`.
3. **S3 bucket.** Create a bucket with any S3-compatible provider, such as OVH Object Storage, Backblaze B2, Cloudflare R2 or Wasabi. Put its endpoint, signing region, bucket name and keys in `ovh-tune.env`. The template lists the endpoint and region for common providers. Prefer keys limited to this bucket. Each run uploads a single archive, typically well under 1 MB.
4. **healthchecks.io (optional).** Create a check and set its **grace time longer than the whole run**, for example 12 hours. Put its ping URL in `HC_PING_URL`.
5. **openstack CLI (optional).** With `python-openstackclient` installed, `launch.sh` creates the instance for you. Without it, `launch.sh` writes a user-data file to paste into the control panel's *post-installation script* box.

## Running

```bash
cd crates/fusion-arena/cloud
cp ovh-tune.env.example ovh-tune.env   # first time only, then fill it in
./launch.sh
```

The instance builds the branch or tag in `REPO_REF` from GitHub, so push your engine changes before launching.

## Stopping early

```bash
openstack server set --property stop=1 <instance-name>
```

The instance checks for this every 30 seconds. It then kills the running build or arena command, uploads what it has, sends a success ping whose summary says `STOPPED ON REQUEST`, and deletes itself. A stopped `tune` keeps every `mean-NNN.json` written so far, and `best.json` is the latest of them, so you can still use the result. A stop ends the whole job: no further steps run. `openstack server delete` also works, but throws the results away.

## When it ends

| Outcome | Instance | healthchecks.io |
| --- | --- | --- |
| Run finished and results uploaded | Deletes itself, so billing stops | Success |
| Run failed, results uploaded | Deletes itself | Fail, with the log tail |
| Upload failed | Powers off, keeping the disk | Fail |
| Instance hung or died | — | Down once the grace time passes |

A powered-off OVH instance is **still billed**. If the upload fails, restart the instance, copy `/root/fusion/<run>.tar.gz` off it, and delete it. The final ping always includes `best.json`, so the tuned params survive even if the instance is lost.

While the run is going, the instance posts the latest tuner line to the check's event log every 10 minutes.

## Collecting the results

```bash
source ovh-tune.env
curl -fsS --aws-sigv4 "aws:amz:$S3_REGION:s3" --user "$S3_ACCESS_KEY:$S3_SECRET_KEY" \
  -o run.tar.gz "$S3_ENDPOINT/$S3_BUCKET/<run>.tar.gz"
tar xzf run.tar.gz   # creates runs/<run>/ and run.log
```

The archive holds the full `tune` output (`best.json`, `mean-NNN.json`, `tune.log`), `match.log`, `promote.log` and `promoted.json` if you ran `promote`, `champion.json`, `commit.txt` and the instance's whole log. Continue from step 4 or 5 of [TUNING.md](../TUNING.md).

## Security

Everything in `ovh-tune.env`, secrets included, goes to the instance as user-data. Any process on the instance can read it from the metadata service, and it may be visible in the OVH control panel. The snake's `API_KEY` is only used to read the live params.
