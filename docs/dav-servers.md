# Calendar and contacts servers (CalDAV, CardDAV)

> **Last reviewed:** 2026-12-28 · **Last updated:** 2026-12-28 · **Change:** minor

What MailCraft does with calendars and contacts on a CalDAV or CardDAV server
([#209](https://github.com/UCSLabs/mailcraft/issues/209)), which servers it has met, and how to help
try one. A preview, in the desktop app only.

## Setting one up

File › Info › Calendars and Contacts, for a mail account. Type the addresses your provider gives, or let
**Find** look for them. Nothing is asked of any server before that.

Two ticks for each account say what is sent:

- **Send my calendar changes**
- **Send my contact changes**

Both are on for a server you set up now. An account that had its server before the ticks were there is
asked once; until you answer, and after a no, its calendars and contacts can only be read here. Taking a
tick away loses nothing: what waits stays, and goes when the tick is back.

Starting MailCraft with `MAILCRAFT_DAV=read` reads from these servers and sends nothing, whatever the
ticks say. `MAILCRAFT_DAV=0` turns all of it off.

## What goes up, and what doesn't

| | Sent | Refused, with the reason |
|---|---|---|
| Appointments | new, changed, deleted | moving one out of a server's calendar |
| Repeating appointments | the whole series changed or deleted; one day left out | a new series; one day changed on its own; a series that has such days |
| Meetings (with other people) | | all changes: they are made on the server. An invitation is answered by mail |
| Contacts (IMAP accounts) | new, changed, deleted, moved between address books | an address book the server lets you only read |

- A change is written into the document the server sent, so what MailCraft doesn't show stays in it.
- It goes only over the version you saw. If the server has another by then, the server's stays and **your
  version is kept**, as an appointment or contact of its own on this computer. The Send/Receive problems
  list says so until you clear it or close MailCraft.
- A server that doesn't say which version of an event it has (no `ETag`, or only a weak one) can't be
  changed safely: MailCraft says so before you change anything.
- An appointment that still waits has a small tray on it in the calendar, and File › Info counts what
  waits. Stopping to use a server, or removing the account, asks first when something does
  (what waits goes with a removed account; after stopping, what you wrote stays on this computer).

**Before you go back to an older version of MailCraft,** let everything be sent (File › Info shows
nothing waiting): 0.18 can make a waiting new contact twice.

## Servers

What people have reported in [#209](https://github.com/UCSLabs/mailcraft/issues/209). "Not tried" means nobody has said,
not that it fails.

| Server | Reading calendars | Reading contacts | Sending appointments | Sending contacts | Worth knowing |
|---|---|---|---|---|---|
| iCloud | Yes | Yes | Yes, single ones | Yes: added, changed, deleted | Needs an app-specific password. Calendars and contacts are on two hosts: leave "These servers have a password of their own" unticked when the mail account already has that password. A changed series, a conflict and working offline are not tried |
| Nextcloud | Yes | Not reported | Yes | Not reported | The user name is the short login, not the mail address. Address: `https://<host>/remote.php/dav/` |
| Radicale | Yes | Not reported | Yes | Not reported | |
| Synology (Calendar and Contacts, DSM 7.4) | Yes | Yes | Not tried | Not tried | |
| mailcow, SOGo | Yes | Not reported | Not tried | Not tried | The user name is the whole address. Address: `https://<host>/SOGo/dav/<address>/Calendar/`. Most of its events may be meetings, which can't be changed from here |
| Infomaniak | Yes | Not reported | Not tried | Not tried | Has a user name and password of its own |
| Baïkal, Stalwart, Fastmail | Not reported | Not reported | Not tried | Not tried | |
| Google, Microsoft | No | No | No | No | Sign in to those accounts instead |

A server has to be reached over `https`; plain `http` works only on this computer.

## Trying a server

Use a **test calendar and a test address book**, never your real ones, and have a second program or a
phone on the same account to see what arrives. Say in #209 which server and version it is, which of these
steps worked, and what MailCraft said where one didn't. Leave out addresses, names and passwords.

1. Appointment: make one here, change its title and time, delete it. Each shows on the phone.
2. On the phone, give an appointment a second alarm. Change its title here. The second alarm is still there.
3. Make a weekly series on the server. Here, change its title, move it by an hour, and delete one day.
4. Change the same appointment on the phone and here before MailCraft has read it again. The phone's
   version stays; yours is on this computer, and the Send/Receive problems say so.
5. Go offline. Make, change and delete an appointment, and close MailCraft. Go online and start it:
   each goes up once.
6. Change an appointment twice within ten seconds. The second change is what stays.
7. Try to change something in a calendar you may only read, and a meeting. Both are refused, with the reason.
8. Contacts: add one, change it, delete it. Then one with a photo, one that is in a group, and one moved
   to another address book. The photo and the group stay.

## Revision history

| Date | Change |
|---|---|
| 2026-12-28 | #209: first version |
