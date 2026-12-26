# Deploying Ambre

This directory holds what a host needs to run Ambre, and nothing that belongs to one hosting
provider. The rules it answers live in `specs/1-Foundations/ambre-spec-server.md`, section 3, "A
deployment runs on any host".

| File | What it holds |
| :--- | :--- |
| `Dockerfile` | the images of the relay, the SFU and the client, and the one-shot preparation of the object store |
| `compose/compose.yml` | the whole suite on one server, for tests and demonstrations (`SRV-310`) |
| `compose/setup.sh` | writes the `.env` of a new stack: its domain, its address and a fresh secret for each service |
| `compose/nginx.conf` | the TLS front on port 443 |
| `compose/Caddyfile` | the web server: the certificate, the client, and the routes to the relay, the object store and the SFU |
| `compose/garage.toml` | the object store |
| `compose/caddy_headers.py` | writes the headers file of a client build as Caddy directives |
| `chart/` | the Helm chart of a Kubernetes cluster (`SRV-309`), and `chart/README.md` says how to install it |

## Run Ambre on one server

**The compose stack is for tests and demonstrations.** It has no redundancy: the object store keeps
one copy of each object (`replication_factor = 1` in `garage.toml`), and Postgres runs one
instance. It ships no backup, so a lost disk loses every document. A team that keeps its documents
runs the chart of `chart/` on a cluster, with stores it backs up (`SRV-310`).

A public demonstration should set the two optional limits of the next section: the bytes each
account stores (`AMBRE_STORAGE_CAP_BYTES`) and how long the instance keeps a document
(`AMBRE_DOCUMENT_RETENTION_DAYS`). Both are off unless set.

The server needs Docker with the compose plugin, `openssl`, a public IPv4 address, and a domain
and its `store.` name whose DNS records point at that address. The firewall opens three ports:

| Port | Why |
| :--- | :--- |
| 80/tcp | the ACME challenge of the certificate, and the redirect to HTTPS |
| 443/tcp | the page, the relay, and TURN for a network that opens nothing else |
| 3481/udp | the media of a call, straight to the SFU |

In `deploy/compose/`:

```bash
./setup.sh ambre.example.org 203.0.113.7 admin@example.org
docker compose up -d --build
```

The first build compiles the relay, the SFU and the client, which takes 20 to 40 minutes. The suite
is then at `https://ambre.example.org`.

Keep `.env`. Each secret in it guards a store of the stack, and a new secret locks the stack out of
its own data. The stack backs up nothing. To keep a demonstration across a lost disk, copy the
volumes `pgdata`, `garagemeta` and `garagedata`, and `.env` with them, by your own means. Redis
keeps nothing that the relay cannot rebuild.

### A LAN with no DNS

A test between a computer and a phone on one LAN has no DNS record for `store.<domain>`. Give the
store a port of the host instead, as the fourth argument of `setup.sh`:

```bash
./setup.sh <domain> 192.168.1.10 internal 192.168.1.10:8444
```

Another port is another origin, so the store still answers outside the origin of the page
(`SRV-392`). The web server binds that port on every address of the host, with no TLS front, and
holds a certificate of the same internal authority as the page. Open the port in the firewall, as
`8444/tcp`, and trust that authority on the phone. A certificate of an ACME authority names no LAN
address, so a LAN stack takes `internal`. A store on port 443 of the page host is the page origin,
and `setup.sh` refuses it.

Give the address of the host as the domain too, and a phone opens `https://192.168.1.10` directly.
A browser names no server when it opens an address, and the front still hands that hello to the
page (`SRV-416`). Calls reach TURN on the same port: the client speaks plain TCP to it, which the
front tells apart from TLS by its first bytes.

## Limits of an instance

An instance stores all that its users upload, unless the operator caps it. Set
`AMBRE_STORAGE_CAP_BYTES` in `.env` to the bytes each account may store, then run
`docker compose up -d` again. The cap counts the snapshots, the deltas and the media of every
document an account owns. A write that takes the owner of its document past the cap is refused
(`SRV-384`). An empty or absent value sets no cap.

Set `AMBRE_DOCUMENT_RETENTION_DAYS` to the days the instance keeps a Prose, Trame or Toile document
after its creation. The relay then deletes each expired document with its objects (`SRV-387`). A
settings document and a Murmure document never expire (`SRV-382`). A retention set or shortened on
a running instance deletes nothing before seven days have passed, so each user can export a
document first (`SRV-388`). An empty or absent value keeps every document.

## Delete an account whose passphrase is lost

A user deletes their own account from the settings. One who lost their passphrase, or never set up
their keys, asks the operator (`SRV-485`). Check who asks: the command needs no proof from them.

1. Read what the account holds. This run changes nothing, and prints the identifier of the account:

   ```bash
   docker compose exec relay ambre-server delete-account ada@example.org
   ```

2. If the account alone owns documents that others use, ask those people first. Either an owner is
   named from the application, or `--with-shared` in the next step deletes them for every member.
3. If the account alone owns an organization, name another member of it as an owner:

   ```bash
   docker compose exec postgres psql -U ambre -d ambre -c "UPDATE organization_members \
     SET role = 'owner' WHERE org_id = '<organization>' AND user_id = '<member>'"
   ```

4. Delete the account, with the identifier the first run printed. Nothing undoes it:

   ```bash
   docker compose exec relay ambre-server delete-account ada@example.org --confirm <id>
   ```

5. The documents of other people still list a deleted account. Ask an owner of each one to remove
   that member in the share dialog, which changes the key of the document.

On a cluster, run the same command with `kubectl exec` in a pod of the relay. The backups of the
instance keep the account for as long as they last.

## How the stack is wired

```mermaid
flowchart LR
    B[Browser] -- "443/tcp, TLS" --> F[nginx front]
    B -- "443/tcp, plain TURN" --> F
    B -- "3481/udp, media" --> S[SFU]
    F -- page --> C[Caddy]
    F -- TURN --> T[coturn]
    T --> S
    C -- "/api" --> R[relay]
    C -- "store.<domain>" --> G[Garage]
    C -- "/sfu/" --> S
    R --> P[(Postgres)]
    R --> D[(Redis)]
    R --> G
```

* **One port 443 serves the page and TURN.** The front reads the first bytes of each connection. A
  TLS hello goes to Caddy, whether it names a server or not, and anything else goes to coturn
  (`SRV-416`). The front opens no
  TLS session, so Caddy holds the one certificate.
* **The SFU runs on the network of the host.** It announces its own address as the one candidate
  of its media, so that address must be the public one (`CALL-141`). No load balancer stands in
  front of it.
* **The stores publish nothing.** Postgres and Redis listen on the network of the stack alone. The
  relay and the S3 API of Garage listen on the loopback of the host, for Caddy.
* **The object store answers under an origin of its own,** `store.<domain>` by default, or a
  `host:port` of a LAN with no DNS. A page
  that a member uploads then never runs in the origin of the client (`SRV-392`). Caddy answers
  each object as bytes to save (`SRV-393`), and admits the page origin alone (`SRV-395`). The
  name needs a DNS record to the host, as the domain does: `setup.sh` writes it into
  `AMBRE_STORE_DOMAIN`.

## Sign-in

The relay signs a user in through an identity provider: Google, or the OpenID Connect issuer of the
organization. Without one, no user can sign in.

| Provider | Variables in `.env` | Redirect address of the client |
| :--- | :--- | :--- |
| Google | `OIDC_GOOGLE_CLIENT_ID`, `OIDC_GOOGLE_CLIENT_SECRET` | `https://<domain>/signin/google` |
| an OpenID Connect issuer | `OIDC_ISSUER`, `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET` | `https://<domain>/signin/oidc` |

`OIDC_ISSUER` is the exact `issuer` that the discovery document of the provider names, over
`https`. A Keycloak realm reads `https://id.example.org/realms/<realm>`, and an Authentik
application reads `https://id.example.org/application/o/<slug>/`. In the provider, register a
confidential client with the authorization code flow and the redirect address above, and grant it
the scopes `openid`, `email` and `profile`. The client must sign its identity tokens under an
asymmetric algorithm, such as RS256. The provider must verify the address of each user: the relay
refuses an address the provider has not verified.

The client build names the same issuer, offers it in place of Google, and follows a sign-in to its
host alone. So run `docker compose up -d --build` after a change of `OIDC_ISSUER`.

The stack runs no identity provider of its own. A provider served under the origin of the suite
would read what the client keeps on the device, and a second origin needs its own name and
certificate. An organization that leaves a provider outside the European Union already runs its
directory: name it here.

## The link key of a thread

The relay signs a receipt of each thread link under `THREAD_LINK_SEED`, and the client refuses to
erase a thread under a receipt that its link key verifies (`SYNC-330`). `setup.sh` draws the seed
and writes its public half as `THREAD_LINK_KEY`. The relay refuses to start under a seed of
another key (`SRV-364`).

The web image pins no key: its client holds an empty link key slot (`ZK-057`). At each start, the
one-shot service `web-files` copies the client into the volume `webfiles`. The one-shot service
`link-key`, of the init image, then writes `THREAD_LINK_KEY` into that copy, and `web` serves it
(`SRV-369`). The patch refuses an empty key, a malformed key and the development key, and `web`
then never starts: `docker compose logs link-key` says why. A client with an empty slot names no
thread, so keep the pair together.

An `.env` written before the link key lacks both values, and `docker compose` then stops. Draw a
pair as `setup.sh` does, add both lines, and run `docker compose up -d`.

**Rotate the link key.** A leaked seed lets anyone sign a receipt, and a receipt over a thread that
does not exist blocks each removal of the channel. A new seed is the only answer, and it needs no
new build:

1. draw a new pair as `setup.sh` does, and replace `THREAD_LINK_SEED` and `THREAD_LINK_KEY` in
   `.env`;
2. run `docker compose up -d --force-recreate relay web-files link-key web`. The relay checks the
   new seed against the new key (`SRV-364`), and `link-key` patches a fresh copy (`SRV-369`);
3. check the served client: `THREAD_LINK_KEY=<key> python3 scripts/link_key.py served https://<domain>`.
   To audit every file it serves, copy them into a directory and run
   `python3 scripts/client_digest.py audit <dir> ambre-client.manifest` (`ZK-063`).

The older key then counts nothing, in no client. The relay keeps no receipt: it signs each one when
it answers a registration, so every link it holds gets a receipt under the new key at its next
registration (`SRV-370`). A thread the relay never linked, which a leaked seed could vouch for, gets
none. A browser asks for the Sync worker again before each use (`SRV-371`), so a reload takes the
new key. A tab open across the rotation keeps the older key until it reloads.

To check the served client against the release manifest, set its key bytes to zero first with
`python3 scripts/link_key.py zero <file> <file>` (`ZK-059`).

## Push notifications

The relay wakes a device whose tabs are all closed through the push service of its browser: Web
Push, signed under a VAPID key (RFC 8292). The push carries no payload, so the push service reads
nothing of a message, and the device fetches what is new over its own socket (`ZK-016`). The relay
learns the endpoint of each device and the level each member set per channel (`PUSH-003`,
`PUSH-010`).

`setup.sh` draws the key as `VAPID_PRIVATE_KEY` and writes `VAPID_SUBJECT`, the contact a push
service may write to, as the address of the site. An empty key turns push off, and the client then
asks no device to subscribe (`PUSH-006`). An `.env` written before push lacks both lines, and the
relay then runs with push off. To turn it on, draw a key and add both lines:

```bash
openssl ecparam -name prime256v1 -genkey -noout -outform DER -out vapid.der
key=$(head -c 39 vapid.der | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
rm vapid.der
printf 'VAPID_PRIVATE_KEY=%s\nVAPID_SUBJECT=https://%s\n' "$key" "<domain>" >> .env
docker compose up -d relay
```

The relay posts to the push services of the major browsers alone: Google, Mozilla, Apple and
Microsoft (`PUSH-005`). `PUSH_SERVICES` replaces that list, as host names split by commas, where a
leading dot admits each subdomain. A new key voids every subscription: each device subscribes again
at its next open.

## Web embeds

A Toile web embed loads a page of another site only when the deployment names that site. Set
`AMBRE_EMBED_SITES` in `.env` to the hosts or `https` origins it admits, split by spaces or commas,
for example `AMBRE_EMBED_SITES=www.youtube.com player.vimeo.com`. Then run
`docker compose up -d --build`: the build writes the sites into the policy of the page. Without the
variable, no embed loads (`SRV-312`). Each entry names one host: a wildcard such as `*.github.io`
fails the build, since it admits the page of any user of that host.

## The stack under test

`just selfhost-test` builds the images, starts the stack on this machine for `localhost` and runs
one test of the browser tier through the front. That stack signs in by a bare name, which the
client build allows only outside a release (`ZK-045`), and takes a certificate of Caddy's own
authority. Neither setting belongs in a deployment.
