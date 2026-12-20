# Google Calendar in Launchpad

Each desktop installation connects one Google account. Users can select several calendars from that account. Launchpad keeps its existing local task storage and one-time iCalendar export. Calendar sync does not need a hosted callback service.

## Configure a desktop build

1. Use [separate development and production Google Cloud projects](https://developers.google.com/identity/protocols/oauth2/policies). Enable the Google Calendar API and configure an External audience for each. Use designated test accounts with non-production calendars during development.
2. Create a **Desktop app** OAuth client. Launchpad opens the system browser, checks the returned state and exchanges the code using PKCE and a temporary redirect to 127.0.0.1. The app gets the account's stable subject and email from Google's authenticated UserInfo endpoint. [Google desktop authorization](https://developers.google.com/identity/protocols/oauth2/native-app)
3. Configure the desktop client's `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` in the process environment or the release build environment. Launchpad reads the environment first and falls back to compile-time values. Do not commit a credential file. Use only desktop client values. Anyone with the binary can extract desktop client configuration. Never embed a server credential or a user's token.
4. Enable the [Calendar scopes](https://developers.google.com/workspace/calendar/api/auth) listed below. Google may issue refresh tokens that expire after seven days for [external projects in Testing](https://developers.google.com/identity/protocols/oauth2#expiration).
5. Build the frontend and desktop executable using the commands in the [README](../README.md). On Linux, provide the D-Bus development headers at build time and a working Secret Service at runtime. On macOS use Keychain and on Windows use Credential Manager. Sign-in fails if the system credential store cannot save the refresh token.

| Scope | Reason |
| --- | --- |
| `openid` and `email` | Identify the connected account and show its address. |
| `https://www.googleapis.com/auth/calendar.calendarlist.readonly` | Display the calendar picker and the user's access level. |
| `https://www.googleapis.com/auth/calendar.events` | Read and change events, including invitations and recurring meetings. |

Google grants the event scope across accessible calendars. Launchpad limits event synchronization to the selected calendars. Calendar access can be revoked at [Google Account connections](https://myaccount.google.com/connections).

## Connect and schedule work

- Open **Integrations → Google Calendar** and connect in your browser. Select calendars, choose an editable default and save. Calendar visibility buttons hide events in the current view. Change the selection in Integrations to stop synchronization for a calendar.
- Open **List deadlines and destinations** in Integrations to enable automatic deadlines and override the default. Existing events stay on their original calendar. Task details offer Inherit, Always sync and Never sync. A deleted Google deadline unlinks only its occurrence. Save the task preference again to relink it.
- Choose **Schedule work** from a task to reserve a timed session. The default deadline event is an all-day event marked free. Work sessions occupy time independently. Task notes, contacts and attachments remain local unless you put them into an event yourself.
- Open **Calendar** to use Day, Week, Month or Agenda. Select an event to edit it. A recurring meeting can be changed for a single date, from that date onward or across the series. An existing exception has its own editor. Sync a new series before editing individual dates. Recurring invitations allow replies for one meeting or the series. Manage splits involving several repeat or exclusion rules in Google Calendar. The local views do not expand events that repeat every minute or second.
- Open **Review** for guest notifications, bulk removals and conflicts. Compare the saved versions and choose which to keep. Check the guest list again before approving delivery. Changes to other meetings continue to sync.
- Use **Disconnect** to pause sync and remove the local credential. Saved data stays on this device. Resolve or discard pending changes before removing the local calendar data. Removing local data does not cancel Google meetings or erase existing backup files.

## Storage and recovery

[Migration 0010](../migrations/0010_calendar.sql) adds the calendar tables. The database keeps provider snapshots, guest addresses, pending changes and task links. Backups contain this data in ordinary SQLite files. Protect them as carefully as the live workspace. OAuth access tokens stay in memory and refresh tokens go to the operating system credential store.

```mermaid
erDiagram
    calendar_account ||--o{ calendar_sources : selects
    calendar_sources ||--o{ calendar_events : contains
    calendar_events ||--o| calendar_changes : queues
    project_items ||--o| calendar_list_settings : configures
    calendar_sources o|--o{ calendar_list_settings : overrides
    project_items ||--o{ project_tasks : contains
    project_tasks ||--o| calendar_task_settings : overrides
    project_tasks ||--o{ calendar_task_links : schedules
    calendar_events ||--o| calendar_task_links : identifies
```

One pending change per event holds the latest desired version. Multiple offline edits coalesce so intermediate versions do not send extra invitations. Pending edits and task mutations commit together. Each selected calendar has a separate sync position, advanced only after all pages are received. A changed Google version pauses that event for review. An interrupted delivery stays pending until reconciled.

The worker runs at startup, on manual refresh, after edits, on reconnect and roughly every five minutes while running. If Google rejects a sync position, Launchpad reloads that calendar and compares the results with pending edits. A disabled or read-only destination never redirects writes to another calendar. Changes made while disconnected wait for review after reconnecting.

Restoring a workspace creates a recovery snapshot, pauses sync and clears saved sync positions. Reconnect the original Google account, refresh and review restored drafts. Earlier backups from schema versions 7 through 9 restore without a calendar connection. To roll back the application, preserve newer drafts and use a backup compatible with the intended binary.

## Verification preparation

Use the scope table above and this walkthrough when preparing the Google review. Record with designated test accounts and synthetic meetings. Keep credentials, tokens and real calendar data out of the recording.

1. Start in a clean workspace. Show the permission explanation, system-browser consent screen and connected email. The stable account identifier prevents restored or pending changes from going to a different account.
2. Show the calendar list, choose a writable calendar and a read-only calendar, and leave another unselected. Demonstrate that the picker needs calendar names and access roles. Launchpad does not change calendar subscriptions or sharing permissions.
3. Create a meeting in Launchpad and show it in Google. Move it in Google, refresh Launchpad and show the changed time. A read-only event permission would prevent editing, scheduling work and responding to invitations. An owned-calendars-only permission would exclude shared team calendars where the user can edit events.
4. Schedule work on a task and show its separate deadline. Demonstrate a pending offline change. Use a consenting test guest to show invitation review and an RSVP.
5. Show disconnect, local data removal and the backup disclosure. Explain how to revoke the Google grant and delete retained backup copies separately.

The published privacy notice should explain that the desktop app exchanges calendar data directly with Google. Event details and guest addresses are stored in the local workspace for offline use. Task titles and dates are sent to the chosen calendar when syncing deadlines. People with access to that calendar may be able to see those details. Selecting a calendar for sync, hiding it in a view, disconnecting and removing local data have different effects. Disconnecting retains cached events. Removing the local copy leaves Google events and previous backups intact.

## Release checks

- Complete [Google's verification process](https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification) as applicable. Verify the domain and prepare the public homepage, support contact, privacy policy, scope justifications and demonstration of the sign-in and calendar flows. Explain local storage, backup retention and account removal.
- Test a signed build with separate profiles and consenting test users. Verify a read-only calendar, sign-in cancellation, credential renewal, revocation and account mismatch after restore. Keep real invitations out of automated tests.
- Edit an event offline, restart, change it in Google, reconnect and select each conflict outcome. Check that invitations and cancellations wait for review. Repeat with a moved occurrence, a series split and an interrupted network request. Verify the resulting events and notifications in the test accounts.
- Run the Rust and frontend checks from the README. Check each desktop platform's browser callback and credential store before distributing that build.
