# Administrator Guide

This guide is for administrators who are deploying lab-resource-manager in their laboratory.

## Setup

### 1. Environment Variables

For systemd deployment, create `/etc/default/lab-resource-manager`:

```env
# Repository Configuration (default implementation: Google Calendar)
GOOGLE_SERVICE_ACCOUNT_KEY=/etc/lab-resource-manager/service-account.json

# Resource Configuration
RESOURCE_CONFIG=/etc/lab-resource-manager/resources.toml

# Data files
IDENTITY_LINKS_FILE=/var/lib/lab-resource-manager/identity_links.json

# Slack Bot Configuration
SLACK_BOT_TOKEN=xoxb-your-bot-token-here
SLACK_APP_TOKEN=xapp-your-app-token-here

# Logging
RUST_LOG=info
```

For development, you can set these as shell environment variables.

**Note**: Notification settings are configured in `config/resources.toml` per resource.

**Running without the Slack bot**: leave out both `SLACK_BOT_TOKEN` and `SLACK_APP_TOKEN`. Reservation change
notifications (sent to the destinations in `resources.toml`) and the MCP server keep working. Slash commands
are not answered, and usage monitoring (`GPU_USAGE_REPORTS_DIR`) does not run, because it messages reservation
holders on Slack. Setting only one of the two tokens stops the start, since it is almost always a mistake.

### 2. Configure the Slack App (App Manifest)

The slash commands and scopes the bot needs are collected in
`deploy/slack-app-manifest.example.yaml` (or `.json`). A version whose wording is in
Japanese is available as `deploy/slack-app-manifest.ja.example.yaml`. A command that is not registered
there will not appear in Slack even while the bot is running.

**Creating a new app**: at [api.slack.com/apps](https://api.slack.com/apps), choose Create
New App → From an app manifest, and paste the file's contents.

**Updating an existing app**: open your app → App Manifest and apply the difference. When a
command is added, it does not reach Slack until you do this.

The name, description, and color are examples — change them to suit your lab. The slash
commands and the scopes are what the bot needs in order to work; changing them breaks it.

The manifest is generated from the code. To rebuild it locally:

```bash
cargo run --bin slack-app-manifest -- --format yaml
cargo run --bin slack-app-manifest -- --format json
```

`--lang` switches only the wording; the commands and scopes are the same either way.

Four bot token scopes are required.

| Scope | What it is for |
| --- | --- |
| `commands` | Receiving slash commands |
| `chat:write` | Posting reservation notifications, replying to actions, rewriting sent messages |
| `files:write` | Uploading the `/free` picture and deleting it a day later |
| `im:write` | Opening the DM channel used to reach someone directly |

The bot also works without `files:write`; `/free` then answers in text only. When updating from
3.4 or earlier, add `files:write` to the App Manifest and reinstall the app to get the picture.

The bot runs in Socket Mode, so no Request URL is needed. The app-level token (`xapp-`)
needs `connections:write`, which is issued from Basic Information rather than the manifest.

### 3. Repository Implementation Setup (Default: Google Calendar)

If using the Google Calendar repository:

1. Create a project in [Google Cloud Console](https://console.cloud.google.com/)
2. Enable Google Calendar API
3. Create a service account and download JSON key
4. Place the key as `secrets/service-account.json`
5. Share your calendar with the service account email

### 4. Resource Configuration

Define GPU servers and rooms in `config/resources.toml`:

```toml
[[servers]]
name = "gpu-server-1"

# Configure notification destinations per resource
[[servers.notifications]]
type = "slack"  # Notifier implementation selection
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
# Optional: Configure timezone for notifications (IANA format)
# If not specified, notifications will show times in the system's local timezone
# timezone = "Asia/Tokyo"

# Optional: Add mock notifications for testing
# [[servers.notifications]]
# type = "mock"
# timezone = "America/New_York"

[[servers.devices]]
id = 0
model = "A100 80GB PCIe"
# Optional: memory in GB, used when searching by total GPU memory
memory_gb = 80

[[servers.devices]]
id = 1
model = "A100 80GB PCIe"
memory_gb = 80

# Optional: devices connected to each other by NVLink (repeatable)
# Every two devices in a group count as connected; write pairs as separate groups
[[servers.nvlink]]
devices = [0, 1]

[[rooms]]
name = "Meeting Room A"
# Optional: capacity, used when searching rooms by number of people
capacity = 5

[[rooms.notifications]]
type = "slack"
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
# timezone = "Europe/London"

# Storage mapping: resource names to backend-specific identifiers
[storage]
type = "google_calendar"

[storage.calendars]
"gpu-server-1" = "your-calendar-id@group.calendar.google.com"
"Meeting Room A" = "room-calendar-id@group.calendar.google.com"
```

Each resource can have multiple notifier implementations configured, and different resources can specify different
notification destinations. The `[storage]` section maps resource names to their storage backend (e.g., Google Calendar IDs).

**GPU memory and NVLink**: `memory_gb` and `[[servers.nvlink]]` are optional. They let a search find GPUs by total memory
or only among NVLink-connected devices. Startup fails if `memory_gb` is 0, if an NVLink group lists fewer than two
devices, or if it lists a device that is not configured.

**Room capacity**: `capacity` is optional. A room search by number of people shows rooms whose capacity is at
least that number; rooms without a capacity are always shown. Startup fails if `capacity` is 0.

**Timezone Configuration**: You can optionally specify a timezone for each notification
destination using IANA timezone names (e.g., `Asia/Tokyo`, `America/New_York`,
`Europe/London`). If not specified, times will be displayed in the system's local
timezone (where the bot is running). When a timezone is configured, times will be
converted to that timezone and displayed with the timezone name, making it easier to
understand local times.

### 5. Notification Message Customization (Optional)

You can customize notification message templates and formatting:

```toml
[[servers.notifications]]
type = "slack"
bot_token = "xoxb-YOUR-BOT-TOKEN"
channel_id = "C01234567..."
timezone = "Asia/Tokyo"

# Message templates (optional)
[servers.notifications.templates]
created = "{user} is using {resource} at {time}"
updated = "{user} changed reservation: {resource} {time}"
ended_early = "{user} ended a reservation early: {resource} {time}"
cancelled = "{user} cancelled reservation: {resource}"
recurring_created = "{user} set up a recurring reservation: {resource} {recurrence} {time}"
recurring_updated = "{user} changed a recurring reservation: {resource} {recurrence}"
recurring_cancelled = "{user} cancelled a recurring reservation: {resource} {recurrence}"
slot_updated = "{user} changed one slot of a recurring reservation: {resource} {time}"
slot_ended_early = "{user} ended one slot of a recurring reservation early: {resource} {time}"
slot_cancelled = "{user} cancelled one slot of a recurring reservation: {resource} {time}"
conflict = "{user} already reserved {resource} at {time}"
conflict_item = "👤 {user}\n📅 {time}\n{resource_label}\n{resource}{notes}"

# Format settings (optional)
[servers.notifications.format]
resource_style = "compact"   # Resource display style
time_style = "smart"         # Time display style
date_format = "md"           # Date format
```

Notifications are about reservations (one-time or recurring). Which template is
used:

| Template | Used when |
| --- | --- |
| `created`/`updated`/`cancelled` | A one-time reservation is created, changed, or cancelled |
| `ended_early` | A one-time reservation is ended early. If unset, `updated` is used when it is set, otherwise the default |
| `recurring_created`/`recurring_updated`/`recurring_cancelled` | A recurring reservation is created, changed across several reserved slots, or cancelled |
| `slot_updated`/`slot_cancelled` | One reserved slot of a recurring reservation is changed or cancelled |
| `slot_ended_early` | One reserved slot of a recurring reservation is ended early. If unset, `slot_updated` is used when it is set, otherwise the default |

A recurring reservation is announced in a single message, not once per
reserved slot. The recurring templates can also use `{recurrence}` (the
recurrence rule, such as "毎週 月・水"); there `{time}` is the period of the
first reserved slot. The old key `deleted` is still read as `cancelled`.

`conflict` is used when a reservation request is rejected due to a conflict.
It is used **only when there is a single conflict**. Unlike
`created`/`updated`/`cancelled`, its placeholders refer to the **existing**
reserved slot that caused the conflict, not the request that was rejected:
`{user}` is its holder, `{time}` is its period, and
`{resource}` is the specific resource that conflicted. It is shown to the
user who attempted the reservation, using the format/template settings of
the conflicting resource's notification config (not a resource-wide
broadcast).

`conflict_item` is used when **multiple conflicts occur simultaneously**,
to list each conflict in a compact format without a heading. When multiple
conflicts happen, the system automatically prepends a count line such as
"2 conflicting reservations" (this line cannot be customized; it is
generated by the builder, not from a template). Each conflict is then
rendered using the `conflict_item` template. If `conflict_item` is not
defined, a default compact format is used.

If a single reservation request covers multiple resources (e.g. reserving
an entire server) and more than one of them conflicts — possibly with
different existing reservations — the resulting messages are shown
together: multiple conflicts display a count line + `conflict_item` list,
single conflict displays using the `conflict` template. No conflict is
silently dropped.

**Placeholders:**

| Placeholder | Description |
| --- | --- |
| `{user}` | User name/Slack mention |
| `{resource}` | Resource information |
| `{time}` | Time period |
| `{notes}` | Notes section with heading (expands to `\n\n📝 備考\n...` if present, empty if absent) |
| `{resource_label}` | Resource label (e.g., 💻 予約GPU; label text is in Japanese) |

**resource_style options:**

| Value | Example Output |
| --- | --- |
| `full` (default) | gpu-server-1 / A100 80GB PCIe / GPU:0 |
| `compact` | gpu-server-1 0,1,2 |
| `server_only` | gpu-server-1 |

**time_style options:**

| Value | Example Output |
| --- | --- |
| `full` (default) | 2024-01-15 19:00 - 2024-01-15 21:00 (Asia/Tokyo) |
| `smart` | 1/15 19:00-21:00 (omits end date if same day) |
| `relative` | 今日 19:00-21:00, 明日 10:00-12:00 |

**date_format options:**

| Value | Example Output |
| --- | --- |
| `ymd` (default) | 2024-01-15 |
| `md` | 1/15 |
| `md_japanese` | 1月15日 |

### 6. GPU Usage Observer Adapter Setup (Optional, Experimental)

The monitoring component that cross-references actual GPU usage against reservations
(e.g., detecting unreserved usage) is pluggable via the `ResourceUsageObserver` port, so
it can be adapted to each lab's infrastructure. Two implementations are currently
available:

| Implementation | Purpose |
| --- | --- |
| Mock | Testing/development only (always returns empty results) |
| `SharedFileResourceUsageObserver` | Reads GPU usage per server via a shared filesystem |

To use `SharedFileResourceUsageObserver`, you need to register the `gpu-usage-reporter`
binary as a cron job on each GPU server. This binary ships alongside the main
`lab-resource-manager` binary in the release archive (e.g.,
`lab-resource-manager-x86_64-unknown-linux-musl.tar.gz`).

**Prerequisites:**

- A shared directory (e.g., NFS) readable/writable from every monitored server
- `nvidia-smi`, `getconf`, and `getent` available on each server (all standard on typical
  Linux setups). `gpu-usage-reporter` itself is a musl static build with no other runtime
  dependencies.

**Setup steps:**

This binary is the "reporting side" of the setup. Deploy it to **every monitored server
individually**, including the one that runs the LRM binary itself, each with its own
`--server-name`.

1. Deploy `gpu-usage-reporter` to every monitored server.
2. Register it in each server's crontab, using that server's own name (example: every minute):

   ```cron
   # crontab on gpu-server-1
   * * * * * /usr/local/bin/gpu-usage-reporter \
       --server-name gpu-server-1 --output-dir /mnt/shared/lrm-gpu-status

   # crontab on gpu-server-2
   * * * * * /usr/local/bin/gpu-usage-reporter \
       --server-name gpu-server-2 --output-dir /mnt/shared/lrm-gpu-status
   ```

   `--output-dir` must point to the same shared directory from every server (see
   Prerequisites). `--server-name` must match a `servers[].name` value in
   `config/resources.toml`, using **that server's own name** — pointing it at another
   server's name overwrites that other server's report with the wrong data.

3. The resulting `{lowercased server name}.json` schema:

```json
{
  "server": "gpu-server-1",
  "generated_at": "2026-07-24T12:00:00+00:00",
  "processes": [
    {
      "device_number": 0,
      "os_user": "alice",
      "started_at": "2026-07-24T10:00:00+00:00",
      "used_memory_mib": 38000
    }
  ],
  "unattributed": [
    {
      "device_number": 1,
      "uid": 100000,
      "started_at": "2026-07-24T11:00:00+00:00",
      "used_memory_mib": 24000
    }
  ],
  "devices": [
    {"device_number": 0, "peak_utilization_percent": 87}
  ]
}
```

Files older than a configured staleness threshold (5 minutes by default) are ignored, so a
stopped cron job doesn't cause stale usage data to be mistaken for still-active usage.

`devices` says how hard each GPU was working during that run. `gpu-usage-reporter` reads
utilization once a second for `--sample-seconds` (30 by default) and reports the **peak**.
The utilization `nvidia-smi` returns is an instantaneous value over a very short window, so
a single reading misses computation that comes in bursts. Keep the value below the run
interval (about 30 seconds for a one-minute cron); the longer the window, the less is missed.
Each run takes that long to finish.

`processes[].used_memory_mib` is what that user has allocated on that device — a per-user
total rather than the device's, so nobody else's processes are counted into it.

`unattributed` lists processes whose real UID could not be resolved to a username on this
host (container UIDs, user-namespace remapping). Their owner is unknown, yet they still
count as evidence that the GPU is occupied. Reports from an older `gpu-usage-reporter`
that writes no such field keep parsing.

Where utilization cannot be read — GPUs that return `[N/A]` for `utilization.gpu`, or an
older `gpu-usage-reporter` that writes no `devices` — the field stays empty. Empty means
"whether it was computing cannot be asked", not "it was not computing", and those GPUs are
judged the way they always were: by whether processes sit on them. A missing
`used_memory_mib` works the same way: the amount goes unmentioned, the judgement still runs.

**Enabling the feature on the main binary side:** the reconciliation loop (comparing
observed usage against reservations, proposing a post-hoc reservation via Slack DM, and
notifying on unauthorized usage) is disabled by default. Set `GPU_USAGE_REPORTS_DIR` to
the same shared directory used by `gpu-usage-reporter` above to enable it:

| Environment variable | Default | Purpose |
| --- | --- | --- |
| `GPU_USAGE_REPORTS_DIR` | (unset = feature disabled) | Shared directory read by `SharedFileResourceUsageObserver` |
| `GPU_USAGE_MAX_STALENESS_SECS` | `300` | How old a report can be before it's ignored |
| `UNRESERVED_USAGE_THRESHOLD_SECS` | `600` | How long unreserved usage must continue before a proposal is sent |
| `IDLE_RESERVATION_THRESHOLD_SECS` | `1800` | How long a reservation must go without any observed usage before its holder is told. Reservations with less time left than this are left alone |
| `IDLE_HELD_GPU_THRESHOLD_SECS` | `3600` | How long a GPU must be held without computation before the reservation holder is told |
| `COMPUTING_GPU_UTILIZATION_PERCENT` | `5` | The utilization at or above which a GPU counts as computing. Setting it to `0` effectively turns off the held-without-computing check |
| `IDLE_HELD_GPU_NOTICES` | `observe` | Whether a GPU held without computation is reported to the reservation holder (`notify`) or only counted in the logs (`observe`) |
| `IDLE_NOTICE_SILENCE_SECS` | `14400` | How long to stay quiet about a reservation after speaking up about it once |
| `RESERVATION_PROPOSAL_DURATION_CANDIDATES_HOURS` | (unset) | Comma-separated hour candidates offered in the Slack DM. When unset, the DM offers lengths suggested from the person's (or the lab's) reservations of the last 90 days, falling back to `1,2,3,5,8` |

**On reservations held without computation:** a process sitting on a GPU is not the same as
computation running on it. Where memory is allocated and then left waiting — a resident
inference server, an open notebook, a stalled training job — the GPU is unavailable to
everyone else while nothing moves forward. If a GPU carrying processes does not
reach `COMPUTING_GPU_UTILIZATION_PERCENT` for `IDLE_HELD_GPU_THRESHOLD_SECS`, the reservation holder gets
a DM.

The judgement does not ask whose processes they are. Container workloads (Docker and the
like) carry UIDs that cannot be traced back to the owner, yet computation on the reserved
device still counts as the reservation being used, and an allocation left behind still
counts as holding it. An OS-username link (`/link-user`) is therefore not a precondition
for this judgement; matching identities is left to unauthorized-usage detection.

GPUs are judged one at a time. One of eight cards computing says nothing about the other
seven. Where only some are at rest, the notice names which ones.

That grace period is longer than the one for a reservation with no processes at all
(`IDLE_RESERVATION_THRESHOLD_SECS`), because the ways of working where waiting is the point
are slow to start back up, and holding them to the same measure would interrupt work that is
going fine. The DM does not force anything: it offers "end it now / keep it / cancel it".

Choosing "keep it" stays quiet for `IDLE_NOTICE_SILENCE_SECS`, not forever. It is a statement
of intent to use the reservation, not a pass for the rest of it. The record also clears the
moment computation actually starts, so the next time work stops, counting starts over.

**Watch before telling:** `IDLE_HELD_GPU_NOTICES` defaults to `observe`, so this way of
judging sends no DMs at all. Nobody should be hurried by a threshold that has not been
checked against how the lab actually works. Each minute the log carries `held` (every
observed GPU at rest), `held_partially` (only some), and `withheld` (a notice that was due
but not sent). Watch for a while, and switch to `IDLE_HELD_GPU_NOTICES=notify` once the
numbers look right. Notices for a reservation with no processes at all — the behaviour that
has been there since 1.7 — are sent regardless of this setting.

When enabled, a user whose OS account is linked (`/link-user`) and who also has a linked
Slack account will receive a DM with buttons for each duration candidate; clicking one
creates the reservation retroactively starting from when usage was first observed.

Usage that conflicts with someone else's existing reservation (i.e. someone is using a
resource reserved by someone else) sends a DM directly to the person actually using it — not
a broadcast to the resource's notification channel — asking them to stop or make their own
reservation. This DM requires the actual user's OS account to be linked to an email address
that also has a linked Slack account; if the OS account observed on the server isn't linked
to anyone, the event is skipped entirely (whether it's unauthorized use is undecidable
without knowing who it is), so linking every server user via `/link-user` is required for
this detection to work.

**Current limitation**: this wiring has been verified with unit/integration tests using mock
adapters, and `gpu-usage-reporter` has been run against a real GPU server (NVIDIA driver
580.x). Sending an actual Slack DM (via `conversations.open`/`chat.postMessage`) has not been
verified in a live environment yet. The Slack app needs the `im:write` and `chat:write`
scopes for the DM to work.

**Checking that DMs arrive, without involving anyone else:** one reservation of your own is
enough to walk the whole path.

1. Check that your Slack account and email address are linked (`/register-calendar`).
2. Reserve one GPU in your own name for a couple of hours (one nobody else is using).
3. Start with `IDLE_RESERVATION_THRESHOLD_SECS=60`, `IDLE_HELD_GPU_THRESHOLD_SECS=60`, and
   `IDLE_HELD_GPU_NOTICES=notify`.
4. Leave the GPU untouched for a few minutes — the no-processes DM arrives.
5. Press "✅ Still using it", then start a process that allocates memory without computing
   (e.g. `python -c "import torch; torch.zeros(1, device='cuda:0'); input()"`).
6. After `IDLE_NOTICE_SILENCE_SECS` passes, the held-without-computing DM arrives.

Put the thresholds back afterwards and return `IDLE_HELD_GPU_NOTICES` to `observe`. While the
thresholds are short, other people's reservations get DMs too — keep that window brief.

### 7. MCP Server Setup (Optional)

Agents such as Claude Code can view, create, change, end early, and cancel reservations through an
embedded MCP (Model Context Protocol) server that runs inside the main
`lab-resource-manager` process. No new binary or systemd service is needed — the HTTP/SSE
listener is started as an additional task within the existing process. The Google service
account key continues to exist only on the single host running LRM.

**Prerequisite**: the lab's servers and members' machines must be able to reach each other
over the same LAN. Exposing it to the internet is out of scope.

**Environment variables:**

| Environment variable | Default | Purpose |
| --- | --- | --- |
| `MCP_LISTEN_ADDR` | (unset = feature disabled) | HTTP/SSE listen address for the MCP server (e.g. `0.0.0.0:8787`) |
| `MCP_TOKENS_FILE` | `/var/lib/lab-resource-manager/mcp_tokens.json` | Persistence file for MCP access tokens |
| `MCP_ALLOWED_HOSTS` | (required; startup fails if unset while `MCP_LISTEN_ADDR` is set) | Comma-separated list of `Host` header values to accept (e.g. `<LRM host>:8787,192.168.1.10:8787`) |
| `MCP_TLS_CERT_FILE` | (unset = TLS disabled) | Path to the MCP server's TLS certificate (PEM). Must be set together with `MCP_TLS_KEY_FILE` |
| `MCP_TLS_KEY_FILE` | (unset = TLS disabled) | Path to the MCP server's TLS private key (PEM). Must be set together with `MCP_TLS_CERT_FILE` |

Set `MCP_ALLOWED_HOSTS` to the actual reachable host name/IP and port combination that
members will use in their client configuration. If `MCP_LISTEN_ADDR` is set (MCP enabled),
`MCP_ALLOWED_HOSTS` is required — leaving it unset causes startup to fail with an error
(fail-closed, so a missed setting can't silently ship unprotected).

Setting only one of `MCP_TLS_CERT_FILE`/`MCP_TLS_KEY_FILE` is a startup error. TLS is
recommended but not required — leaving both unset falls back to plain HTTP with a warning
that the Bearer token will be sent unencrypted.

**Setting up TLS (recommended):**

To avoid sending Bearer tokens in plaintext over the LAN, TLS is strongly recommended.
Create a self-signed internal CA once, then issue a server certificate from it for the LRM
host:

```bash
# 1. Create an internal CA (one-time)
openssl req -x509 -newkey rsa:4096 -keyout ca.key -out ca.crt -days 3650 -nodes \
  -subj "/CN=lab-resource-manager internal CA"

# 2. Issue a server certificate for the LRM host, signed by that CA
#    (include the actual host name/IP in the SAN)
openssl req -newkey rsa:2048 -keyout mcp.key -out mcp.csr -nodes -subj "/CN=<LRM host>"
openssl x509 -req -in mcp.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -out mcp.crt -days 825 \
  -extfile <(echo "subjectAltName=DNS:<LRM host>,IP:<LRM host IP>")
```

```bash
MCP_TLS_CERT_FILE=/etc/lab-resource-manager/mcp.crt
MCP_TLS_KEY_FILE=/etc/lab-resource-manager/mcp.key
```

**Client-side trust**: certificate trust is a matter of the OS-level trust store, not
per-application configuration, so `ca.crt` doesn't need to be handed out to every member's
laptop individually. If your team already runs agent sessions (e.g. Claude Code) from a
shared machine — such as a shared GPU server members SSH into — registering `ca.crt` in
that machine's system trust store once is enough: every process running there
(regardless of which HTTP library the MCP client uses internally) then automatically
trusts it:

```bash
# Run on each shared machine where your team's agent sessions run (Debian/Ubuntu example)
sudo cp ca.crt /usr/local/share/ca-certificates/lab-resource-manager.crt
sudo update-ca-certificates
```

Trusting a CA is a passive client-side setting and grants no one any new access (actual
authorization is still enforced by the Bearer token). If members later want to connect
from their own laptops too, add the same `ca.crt` there as well.

**Authentication: the `/mcp-token` command**

Members run the following in Slack to obtain their own personal access token:

```text
/mcp-token
```

The token is shown in an ephemeral message visible only to the requester, sent to the
email address linked to their Slack account (via `/link-user` or `/register-calendar`).
Re-running the command issues a new token and revokes the previous one (one token per
person).

**Example member-side configuration (`.mcp.json`):**

```json
{
  "mcpServers": {
    "lab-resource-manager": {
      "url": "https://<LRM host>:8787/mcp",
      "headers": {
        "Authorization": "Bearer <issued token>"
      }
    }
  }
}
```

(Use `http://` instead of `https://` if TLS is not configured.)

**Available tools:**

| Tool | Description |
| --- | --- |
| `list_resources` | List the resources that can be reserved (GPU servers with their devices, rooms) |
| `find_candidates` | Find the earliest start per server (or room) that fits a requirement: GPU count or total VRAM, server, NVLink (prefer / require), or a room by name or number of people; lists any yieldable reservations it would take time from |
| `check_availability` | Check when each resource is free in a period (up to 60 days, filterable by server or room) |
| `list_reserved_slots` | List every reserved slot overlapping the next 60 days (including running ones) |
| `list_my_reserved_slots` | List the caller's reserved slots overlapping the next 60 days |
| `get_reserved_slot` | Get a reserved slot's details by reserved slot ID |
| `get_reservation` | Get a reservation's details by reservation ID (with its recurrence rule if recurring) |
| `create_reservation` | Create a one-time reservation (GPU server or room). `sharing` decides whether others may book the same resources at the same time: `exclusive` (default), `shared` (overlaps only with other `shared` reservations) or `yieldable` (anyone may book over it; the overlapped time is given up and the holder gets a Slack DM) |
| `update_reserved_slot` | Change the time or notes of one of your reserved slots |
| `end_reserved_slot_early` | End one of your running reserved slots now, releasing the remaining time |
| `cancel_reserved_slot` | Cancel one of your reserved slots (other slots of a recurring reservation stay) |
| `cancel_reservation` | Cancel one of your reservations entirely (every slot of a recurring one) |

Write tools treat the email address linked to the caller's Bearer token as the reservation
holder. Changing or cancelling someone else's reservation is rejected by the same
authorization rule used by `/reserve` (holder only).

TLS itself (handshake succeeding with a self-signed certificate, rejection when the CA
isn't trusted, and the auth middleware still requiring a Bearer token independently of the
TLS layer) has been verified in the development environment.

**Current limitation**: connecting over HTTP/SSE from another machine on the LAN,
exercising `/mcp-token` against a real Slack workspace, and confirming that a real MCP
client (e.g. Claude Code) actually trusts a CA registered on a shared machine, have not
been verified — the development Docker sandbox cannot exercise any of these.

## Running the System

### Service Management

```bash
# Start the service
sudo systemctl start lab-resource-manager

# Stop the service
sudo systemctl stop lab-resource-manager

# Check status
sudo systemctl status lab-resource-manager

# View logs
sudo journalctl -u lab-resource-manager -f

# Enable on boot
sudo systemctl enable lab-resource-manager
```

### Administrator Commands

Administrators can link another person's identity to their email address:

```text
/link-user
```

This opens a modal where a radio button switches between two link targets:

- **Slack User**: select a Slack user and enter their email address. Grants Google Calendar
  access, same as before.
- **OS Username**: select the GPU server and enter the person's OS username together with
  their email address. This is what makes the unreserved-usage-proposal and
  unauthorized-usage-DM features described above able to identify who is actually running a
  process — without it, an observed OS username can never be resolved to a person.

### Checking That Monitoring Works

Whether usage monitoring is currently working can be checked from Slack:

```text
/lrm-status
```

The reply — visible only to you — states the running version of
lab-resource-manager, how long it has been up, and how each server's report is
arriving.

```text
🤖 lab-resource-manager 1.7.0 ・ 起動から3日4時間

🔍 実利用の監視
✅ `Thalys` 1分前のレポート
⚠️ `Freccia` 42分前のレポートで止まっています
❌ `Alfa` レポートが届いていません（gpu-usage-reporter の実行を確認してください）

突合は1分ごと。5分より古いレポートは使いません。30分使われていない予約と、1時間計算が走らないGPUは予約者に知らせます。
```

| Mark | State | Where to look |
| --- | --- | --- |
| ✅ | Usage is known | — |
| ⚠️ | A report arrives, but it is old | Whether `gpu-usage-reporter` on that server is falling behind |
| ❌ | No report, or it cannot be read | The cron entry, and write access to the shared directory |

When monitoring stops, the post-hoc reservation proposals and the idle-reservation
notices simply go quiet — nobody is told. Check this periodically.

Below that, the reply lists how quickly the bot has answered Slack, per kind of
operation (slash command name, button `action_id`, or modal `callback_id`): the
median, the 99th percentile and the maximum, for the last hour and since start.
The time runs from receiving the operation to finishing it, including the calls the
bot makes to Slack and Google Calendar on the way. Percentiles are read from a
histogram and may be shown up to about 19% high. The figures are kept in memory and
start over when the bot restarts.

```text
⏱️ 応答時間（操作を受け取ってから処理を終えるまで。Slack・Google カレンダーとの通信を含む）

• `/free`　直近1時間: 12回 中央値 40ms・99% 95ms・最大 95ms ／ 起動から: 80回 中央値 38ms・99% 120ms・最大 140ms
• `free_show_day`　直近1時間: 3回 中央値 610ms・99% 840ms・最大 840ms ／ 起動から: 20回 中央値 580ms・99% 1.2s・最大 1.2s
```

Using the command requires registering the `/lrm-status` slash command in your Slack
app settings ([api.slack.com/apps](https://api.slack.com/apps) → your app → Slash
Commands).

### Logs

Logs go to journald as structured records. `RUST_LOG` controls the level for everything the
service emits.

```bash
# Follow the log
sudo journalctl -u lab-resource-manager -f

# Read fields instead of formatted lines
sudo journalctl -u lab-resource-manager -o json | jq 'select(.MESSAGE | contains("reservation created"))'
```

Each polling pass ends with a one-line summary, which is the quickest way to notice something
is off:

```text
reconcile pass finished
  observed=6 reserved_slots_in_progress=5 matched_to_a_reserved_slot=5
  unreserved_sessions=1 failures=0 elapsed_ms=412
change detection pass finished
  reservations=23 appeared=0 disappeared=0 notifications=0 elapsed_ms=380
```

A count that jumps or an `elapsed_ms` that grows points at a problem well before anything
visibly breaks. `appeared`/`disappeared` count reserved slots coming and going;
`notifications` counts the messages actually sent. A recurring reservation's slots are
announced together, so `notifications` can be lower than the slot changes.

Set `RUST_LOG=debug` to also see per-step detail (form parsing, modal handling, individual
Slack API calls). This is verbose and meant for investigating a specific problem, not for
normal operation.

**Personal information in logs**: logs contain the email addresses and OS usernames of the
people who make reservations. This is deliberate — it is what makes it possible to answer who
booked or cancelled something. Access is limited to whoever can read journald (the `adm` and
`systemd-journal` groups). If you forward these logs to an external collector, that personal
information leaves the host, so decide whether that is acceptable first.

**Tracing a message a member asks about**: every message the service posts is logged with the
`channel` and `ts` that Slack assigned it, which together identify that message. Given a Slack
permalink of the form `.../archives/<channel>/p<digits>`, the `ts` is those digits with a dot
inserted before the last six.

```bash
# find the log line for a message the member linked to
sudo journalctl -u lab-resource-manager | grep 'ts=1785207600.123456'
```

The line also carries the reservation id and recipient, so a report of "this notification looks
wrong" can be traced back to the reservation it came from. Ephemeral messages (the private
replies to slash commands and buttons) are the exception: Slack returns no identifier for them,
so they cannot be located this way.

## Installation

Download the latest release from [GitHub Releases](https://github.com/kano-lab/lab-resource-manager/releases) and run:

```bash
# Extract and install
tar -xzf lab-resource-manager-x86_64-unknown-linux-gnu.tar.gz
sudo bash deploy/install.sh
```

This installs:

- `/usr/local/bin/lab-resource-manager` - Main binary
- `/etc/lab-resource-manager/` - Configuration directory
- `/var/lib/lab-resource-manager/` - Data directory
- `/etc/systemd/system/lab-resource-manager.service` - systemd service

See [Migration Guide](MIGRATION.md) if upgrading from Docker deployment.

### Applying Minor and Patch Releases Automatically (Optional)

Run `deploy/auto-update.sh` nightly from a systemd timer and it replaces the binary whenever a newer
release with the installed major version is out. Major versions carry breaking changes, so they are
never applied automatically; the log only notes that one is available.

```bash
sudo install -m 755 deploy/auto-update.sh /usr/local/sbin/lab-resource-manager-auto-update
sudo cp deploy/lab-resource-manager-update.service deploy/lab-resource-manager-update.timer /etc/systemd/system/
# Record the running version (the binary does not answer --version without its environment)
sudo mkdir -p /var/lib/lab-resource-manager-updater
echo 3.0.0 | sudo tee /var/lib/lab-resource-manager-updater/installed-version
sudo systemctl daemon-reload
sudo systemctl enable --now lab-resource-manager-update.timer
```

Before replacing anything it checks the following, and fails without changing anything if one does not hold:

- the release is neither a draft nor a pre-release
- the downloaded archive's sha256 matches the digest GitHub reports for the asset
- the archive's `deploy/lab-resource-manager.service` is identical to the installed one (a release that
  changes the unit is installed by hand with `install.sh`)

After the restart, the service has to stay active with the same PID for 60 seconds. If it does not, the
previous binary is put back, the service is restarted on it, and `lab-resource-manager-update.service`
ends as failed. The previous binary is kept at `/usr/local/bin/lab-resource-manager.prev`.

The `x86_64-unknown-linux-musl` archive is used by default. To use the gnu build, add
`Environment=LRM_UPDATE_TARGET=x86_64-unknown-linux-gnu` to the unit's `[Service]` section.

```bash
# See what happened
systemctl list-timers lab-resource-manager-update.timer
sudo journalctl -u lab-resource-manager-update.service
# Check right now
sudo systemctl start lab-resource-manager-update.service
```

After installing a major version by hand, write that version into `installed-version` too. Otherwise the
updater keeps looking for releases of the old major version.
