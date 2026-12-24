# User Guide

## Table of Contents

- [Introduction](#introduction)
  - [Reservations and Reserved Slots](#reservations-and-reserved-slots)
- [Getting Started](#getting-started)
  - [1. Register Your Email Address](#1-register-your-email-address)
  - [2. Reserve a Resource](#2-reserve-a-resource)
- [Reserving Directly in Your Calendar App](#reserving-directly-in-your-calendar-app)
  - [Recurring Reservations](#recurring-reservations)
- [Notifications](#notifications)
  - [Notification Content](#notification-content)
  - [Buttons on Notification Messages](#buttons-on-notification-messages)
  - [Notifications for Recurring Reservations](#notifications-for-recurring-reservations)
  - [When a Reserved Slot Goes Unused](#when-a-reserved-slot-goes-unused)
- [Using AI Agents via MCP (Optional)](#using-ai-agents-via-mcp-optional)
- [Slack Command Reference](#slack-command-reference)
  - [`/register-calendar`](#register-calendar)
  - [`/reserve`](#reserve)
  - [`/free`](#free)
  - [`/mcp-token`](#mcp-token)

## Introduction

lab-resource-manager is a reservation system that manages laboratory resources, such as GPU servers and
meeting rooms, as events in a calendar app.

There are two ways to reserve a resource: use the `/reserve` command in Slack to open a modal, or
[open your calendar app directly and create an event](#reserving-directly-in-your-calendar-app). Both
produce the same kind of reservation, so feel free to stick with whichever one you like.

The full list of commands is in the [Slack Command Reference](#slack-command-reference) at the end.

### Reservations and Reserved Slots

This guide keeps these words apart:

| Word | Meaning |
| --- | --- |
| Reservation | A promise to hold resources for some time. It is what you create and cancel. It is either a one-time reservation or a recurring reservation |
| One-time reservation | A reservation for a single period |
| Recurring reservation | A reservation created in your calendar app with a repeat setting such as "weekly" |
| Reserved slot | A stretch of time a reservation actually holds. A one-time reservation has one; a recurring reservation has one each time it repeats |

For example, a recurring reservation for "every Monday, 10:00–12:00" holds the reserved slots
Nov 18 10:00–12:00, Nov 25 10:00–12:00, and so on. A reserved slot is time you have held with a
reservation, not an open slot waiting to be booked. Overlap checks, unused notices, and "End now"
work on reserved slots. For a one-time reservation, the reservation and its slot are the same thing.

## Getting Started

The first time you use this, two commands get you reserving:

### 1. Register Your Email Address

```text
/register-calendar <your-email@example.com>
```

This links your Slack user to the calendar app account that actually holds the reservations.
Register the email address you use with that calendar app.

**Registering grants you:**

- Automatic edit access to the calendar resources (GPU servers, meeting rooms, etc.)
- A Slack mention whenever you have a reservation

You'll get one invitation email from the calendar app for each resource you're granted access to, so a lab
with several GPU servers and rooms means several emails at once. Accept each one.

If you run `/reserve` before registering, the registration modal opens first, so you don't need to run
this command up front.

**Example:**

```text
/register-calendar alice@example.com
```

### 2. Reserve a Resource

```text
/reserve
```

This opens the "空きを探す" (find availability) modal. Choose the conditions and the matching candidates
are listed at the bottom; they are re-listed as soon as you change anything.

- **予約対象** (what): a GPU or a room
- **サーバー** (GPUs): any server, or one of them
- **必要な GPU** (GPUs): type a number of GPUs, or pick a total VRAM from "必要 VRAM 量から検索". After typing,
  press Enter or "この条件で探す"
- **部屋** (rooms): pick a room, or leave it open and type **利用人数** (number of people) to see rooms whose
  capacity is large enough
- **予約開始日時** (start): now, in 30 minutes, in 1 or 3 hours, today, tomorrow, or a date and time. If nothing
  is free then, candidates start as soon as something is
- **利用時間** (length): buttons made from recent reservation lengths, "ほかの時間" (other lengths), or an end time

"▸ 詳細設定" (details) adds:

- **NVLink**: prefer (default; NVLink-connected GPUs are chosen first) or require
- **譲渡可の予約**: overlap them (default) or avoid them
- **GPU を選ぶ**: with a server chosen, pick GPUs one by one

Each candidate shows the GPU model and total VRAM, whether the GPUs are NVLink-connected, and the time.
Its "予約" button opens a confirmation where you set:

- **Start and end**: prefilled from the candidate; you can change them there
- **占有設定** (occupancy): 占有 (default; nobody else can book this time), 共有 (shared; overlaps only with other
  共有 reservations) or 譲渡可 (yieldable; someone booking over it takes the overlapped time).
  "▸ 占有設定について" explains them
- **Your past notes** (optional) and **notes** (optional)

The result, with the reservation's details, appears on the same screen. If someone else booked the same
resources between seeing the candidate and confirming, the screen stays open and shows their reservation
and the nearest alternatives; "条件を変える" goes back to the search.

A candidate marked "譲ってもらう" overlaps someone's 譲渡可 reservations; who gives up which time is listed
under it. Reserving it takes only the overlapped time (a reservation overlapped in the middle is split in
two), and each holder gets a DM.

Use `/free` if you want to check what's available first. Its "Reserve what's free" button opens this same
screen, starting from now.

## Reserving Directly in Your Calendar App

You can also reserve a resource without Slack, by opening your calendar app directly and creating an
event. The `/reserve` modal creates the same kind of event internally.

### Device Specification Format

When reserving resources like GPU servers, you can specify which devices to use in the calendar event title.

#### Basic Specification Methods

- **Single Device**: `0` → Device 0
- **Range**: `0-2` → Devices 0, 1, 2
- **Multiple**: `0,2,5` → Devices 0, 2, 5
- **Mixed**: `0-1,6-7` → Devices 0, 1, 6, 7

#### Reservation Examples

In the calendar event title, write the device specification:

```text
0-2
```

This indicates devices 0, 1, and 2 are in use.

```text
0,3,5
```

This indicates devices 0, 3, and 5 are in use.

**Note**: The event title should contain only the device specification. If you need to add a
description, use the event's description field instead.

### Meeting Room Reservations

For meeting room reservations, device specification is not needed. Simply create a calendar
event as usual.

```text
Lab Meeting
```

### Recurring Reservations

Creating an event with a repeat setting such as "weekly" makes a recurring reservation. Devices
are specified the same way as for a one-time reservation. Changing or deleting "this event only"
changes that reserved slot alone; the recurring reservation and its other slots stay as they are.

## Notifications

The system periodically checks the reservations in the calendar app and sends notifications to the
configured Slack channels when changes are detected.

### Notification Content

Notifications include the following information:

- User's name (with Slack mention if email address is registered)
- Resource name (GPU server name, meeting room name, etc.)
- Devices in use (for GPUs)
- Usage period

When you register your email address with the `/register-calendar` command, you will be automatically mentioned in Slack
for your reservations, making it easier to notice notifications.

### Buttons on Notification Messages

Notifications about a one-time reservation, and about a single reserved slot of a recurring
reservation, carry buttons for acting on that reserved slot.

- **🔄 更新 (Update)**: Change the time or the notes of the reserved slot
- **⏹️ 今すぐ返却 (End now)**: End a running reserved slot at this moment and open the remaining
  time to others. The time you actually used stays on record
- **❌ キャンセル (Cancel)**: Drop the reserved slot entirely, leaving no record of the time used

Use "End now" when you finish earlier than planned, and "Cancel" when you are not going to use
the resource at all. On a slot of a recurring reservation, the button acts on that slot only;
the recurring reservation and its other slots stay. You can only act on your own reservations.

### Notifications for Recurring Reservations

A recurring reservation is announced as one reservation in a single message, not once per
reserved slot.

- **Creating a recurring reservation**: one "🔁 新規定期予約" message, with the interval
  (such as "毎週 月・水")
- **Cancelling a recurring reservation**: one "🗑️ 定期予約キャンセル" message
- **A change reaching several reserved slots** (a new time of day, cutting it short):
  one "🔁 定期予約変更" message
- **Changing or ending early a single reserved slot**: one "🔄 定期予約の予約枠を変更" message
- **Cancelling a single reserved slot**: one "🗑️ 定期予約の予約枠をキャンセル" message
- **A later slot coming into view as time passes**: nothing (no reservation was added)

Notifications about a recurring reservation as a whole carry no buttons: the buttons act on one
reserved slot, and a message about the whole reservation cannot say which.

### When a Reserved Slot Goes Unused

When GPU usage monitoring is enabled, the bot sends you a direct message when a
GPU in your reserved slot has gone unused for a while. There are two cases:

- **None of your processes are there**: nothing of yours is running on the GPU you reserved
- **Held without computing**: your processes are running and GPU memory is allocated, but no
  computation has run for a while — an inference server left resident, a notebook left open,
  a training job that stalled

The second kind of notice names which GPUs, how much memory you have allocated on them, and
the peak utilization seen over that stretch, so you can weigh it against what you know you
are doing. It waits longer than the first kind before reaching you.

GPUs are judged one at a time. Reserve eight and run one, and you hear about the other seven.
If you are still using the rest, leave things as they are; if you are done with all of them,
you can end the reservation and take out a smaller one.

- **⏹️ 今すぐ返却 (End now)**: End the reserved slot at that moment and open the remaining time
  to others (the time you used stays on record)
- **✅ まだ使う (Still using it)**: You are about to use it — you won't be told about this slot for a while
- **❌ 予約をキャンセルする (Cancel the reservation)**: Cancel a one-time reservation. On a slot of a
  recurring reservation the button reads "❌ この予約枠だけキャンセルする" (cancel this slot only), and
  the recurring reservation and its other slots stay

This is not meant to rush you. It exists so a reserved slot you held and forgot about doesn't
keep others waiting. If you still intend to use it, press "✅ Still using it" and carry on —
though the quiet lasts a while rather than forever. If it still goes unused after that, you
will hear about it again.

Whose processes they are does not matter: computation running inside Docker or any other
container still counts as your reserved slot being used.

Some reserved slots are never reported:

- Slots on a server that cannot be observed (without a report, whether it is in use is unknown)
- Meeting room slots
- Slots that are about to end

## Using AI Agents via MCP (Optional)

If the MCP (Model Context Protocol) server is enabled, you can let agents like
Claude Code view, create, change, end early, and cancel reservations directly on your
behalf, without going through Slack for every request.

### Get Your Access Token

```text
/mcp-token
```

This requires your email address to already be linked (via `/register-calendar`). The
token is shown only to you, in a message only you can see. Re-running the command issues a
new token and immediately revokes the previous one — keep your token private and don't
share it, since anyone holding it can act as you (create or cancel reservations in your
name).

### Configure Your MCP Client

Add the server to your client's MCP configuration (e.g. `.mcp.json`), using the URL your
admin provides and the token from `/mcp-token`:

```json
{
  "mcpServers": {
    "lab-resource-manager": {
      "url": "https://<lab-resource-manager host>:8787/mcp",
      "headers": {
        "Authorization": "Bearer <your token>"
      }
    }
  }
}
```

Ask your admin for the exact URL (host, port, and whether it's `http://` or `https://`).

### What You Can Do

- List the resources that can be reserved (GPU servers with their device numbers, meeting rooms)
- Check when each resource is free in a given period
- List all upcoming reserved slots, or just your own
- Look up a reserved slot, or a reservation (with its recurrence rule if it is recurring), by ID
- Create a one-time reservation (GPU server or meeting room)
- Change the time or notes of one of your reserved slots
- End one of your running reserved slots early, releasing the remaining time
- Cancel one of your reserved slots, or a whole reservation (every slot of a recurring one)

Ending early shortens the reserved slot to the current time, so the time you used stays on
record. Cancel instead when the slot should not have existed at all.

You can only change, end early, or cancel your own reservations — the same rule that applies
to `/reserve` in Slack.

## Slack Command Reference

| Command | What it does |
| --- | --- |
| [`/register-calendar <email>`](#register-calendar) | Register your email address |
| [`/reserve`](#reserve) | Reserve a resource |
| [`/free`](#free) | List what's free right now |
| [`/mcp-token`](#mcp-token) | Get an MCP access token |

### `/register-calendar`

```text
/register-calendar <your-email@example.com>
```

Links your Slack user to the calendar app account that holds the reservations. Registering grants
automatic edit access to the calendar resources and gets you a Slack mention on your own reservations.

See [Getting Started](#1-register-your-email-address) for the full walkthrough.

### `/reserve`

```text
/reserve
```

Opens the find-availability modal. Choose when, how long and how much; pick a candidate and confirm it
to create the reservation.

See [Getting Started](#2-reserve-a-resource) for the full walkthrough.

### `/free`

```text
/free
```

Lists the resources you can use right now and draws the next 24 hours as a picture. The buttons below
switch to another day. If the picture cannot be shown, the reply is text only. The reply is visible only
to you and is not posted to the channel.

### `/mcp-token`

```text
/mcp-token
```

Issues an access token that lets an AI agent act on reservations through the MCP server. Requires your
email address to already be linked via `/register-calendar`. The token is shown only to you; re-running
the command issues a new token and immediately revokes the old one. Don't share it.

See [Using AI Agents via MCP](#using-ai-agents-via-mcp-optional) for the setup walkthrough.
