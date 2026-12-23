# Release notes

The release workflow publishes this file as the notes of the next tag (`.github/workflows/release.yml`).
It names what an install built from an earlier commit must change before it upgrades. A release
that changes nothing for an operator empties the list below once its tag is published.

## Before you upgrade

### 1. Name the address blocks of the nodes: `networkPolicy.nodeCidrs`

The chart has a new value, `networkPolicy.nodeCidrs`. It names the address blocks of the nodes. The
web server reaches the signalling port of the SFU on these blocks alone (`SRV-361`). The chart
renders nothing without a block, or with a block wider than /8 for IPv4 or /32 for IPv6
(`SRV-362`). An upgrade of an existing install must set it, for example:

```bash
helm upgrade ambre oci://ghcr.io/ambre-suite/charts/ambre --version <version> -n ambre \
  --reuse-values --set-json 'networkPolicy.nodeCidrs=["10.0.1.0/24"]'
```

Name the subnet of the nodes, not the range of the pods (`deploy/chart/README.md`).

### 2. Add the thread link seed: `thread-link-seed`, `THREAD_LINK_SEED`

The relay signs a receipt of each thread link under a seed of its own (`SRV-363`). An existing
install must add that seed before the relay starts:

| Install | Where the seed goes |
| :--- | :--- |
| the chart | the key `thread-link-seed` of the Secret that `existingSecret` names |
| the compose file | the line `THREAD_LINK_SEED` of the `.env` |

### 3. Add its public key: `thread-link-key`, `THREAD_LINK_KEY`

The public half of that seed goes beside it:

| Install | Where the key goes |
| :--- | :--- |
| the chart | the key `thread-link-key` of the same Secret |
| the compose file | the line `THREAD_LINK_KEY` of the `.env` |

The relay checks its seed against that key, and refuses to start under another key (`SRV-364`).
Draw the pair once, and keep the two values together:

```bash
openssl genpkey -algorithm ed25519 -outform DER -out link.der
seed=$(tail -c 32 link.der | od -An -v -tx1 | tr -d ' \n')
key=$(openssl pkey -inform DER -in link.der -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
rm link.der
# The chart:
kubectl -n ambre patch secret ambre --type merge \
  -p "{\"stringData\":{\"thread-link-seed\":\"$seed\",\"thread-link-key\":\"$key\"}}"
# The compose file:
printf 'THREAD_LINK_SEED=%s\nTHREAD_LINK_KEY=%s\n' "$seed" "$key" >> .env
```

A new install gets both values from `deploy/chart/secret.sh` or `deploy/compose/setup.sh`.

### 4. The patch step writes the key into a copy of the client

The published web image pins no link key: its client holds an empty key slot (`ZK-057`). Before the
web server starts, a patch step writes the key of the install into a copy of the client:

| Install | Patch step |
| :--- | :--- |
| the chart | the init container `link-key` of the web pod writes `thread-link-key` into the copy that Caddy serves (`SRV-365`) |
| the compose file | the one-shot service `link-key` writes `THREAD_LINK_KEY` into the volume that `web` serves, and `web` starts after it (`SRV-369`) |

The patch refuses an empty key, a malformed key and the development key. The web server then does
not start, and the log of `link-key` says why. The log is
`kubectl logs <web pod> -c link-key` for the chart, or `docker compose logs link-key` for compose.

### 5. Optional: turn on push notifications with `vapid-private-key`, `VAPID_PRIVATE_KEY`

The relay can wake a device whose tabs are closed, under a VAPID key of its own (`PUSH-006`). An
install without the key keeps running, with push off. To turn it on, draw a key and add it:

| Install | Where the key goes |
| :--- | :--- |
| the chart | the key `vapid-private-key` of the Secret that `existingSecret` names |
| the compose file | the lines `VAPID_PRIVATE_KEY` and `VAPID_SUBJECT` of the `.env` |

`deploy/README.md` and `deploy/chart/README.md` draw the key and restart the relay.

### 6. Check a deployment against the manifest

The served Sync worker holds the key of the install, so its bytes differ from the release. One
command zeroes the key in a copy, decodes each brotli copy against the file beside it, and checks
every file against the manifest of the release (`ZK-059`, `ZK-063`):

```bash
python3 scripts/client_digest.py audit <copy> ambre-client.manifest
```

A browser asks the brotli copy of each file, so a check that skips them reads another client.

## Verify the images and the chart

Each image of `ambre-images.txt` carries a signed provenance attestation, and so does the chart
that `ambre-chart.txt` names (`SRV-354`, `SRV-403`). Verify both lists before an install pulls
anything (`deploy/chart/README.md`):

```bash
gh release download <tag> -R ambre-suite/ambre -p ambre-images.txt -p ambre-chart.txt
cat ambre-images.txt ambre-chart.txt > ambre-release.txt
python3 scripts/image_provenance.py verify ambre-release.txt \
  --source-ref refs/tags/<tag> --source-digest "$(git rev-parse <tag>^{commit})"
```
