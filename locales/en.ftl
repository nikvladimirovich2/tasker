# Tasker — English (reference file: every other language must have exactly the same keys)
app-title = Tasker

## Views
view-today = Today
view-upcoming = Upcoming
view-background = Background
view-onhold = On hold
view-done = Completed
view-settings = Settings
view-empty = Nothing here.

## Quick add and search
quick-add-hint = New task… (!1 high priority, @tomorrow 18:30 due)
quick-add-error-title = Type a title before the !priority and @date parts.
quick-add-error-date = Could not understand the date: { $expr }
search-hint = Search title and description

## Statuses
status-todo = To do
status-in_progress = In progress
status-waiting = Waiting
status-paused = Paused
status-postponed = Postponed
status-done = Done
status-cancelled = Cancelled

## Priorities
priority-high = High
priority-medium = Medium
priority-low = Low
priority-none = No priority

## Task fields
field-title = Title
field-description = Description
field-status = Status
field-priority = Priority
field-due = Due
field-due-hint = e.g. tomorrow 18:30, 31.12 10:00, in 2h
field-repeat = Repeat
field-return = Back to "To do" on
field-created = Created
field-updated = Changed
field-completed = Completed
field-history = History
due-none = No due date
due-clear = Remove due date
due-invalid = Could not understand this date.
due-today = Today { $time }
due-tomorrow = Tomorrow { $time }
due-overdue = Overdue

## Repeat rules
repeat-none = Does not repeat
repeat-daily = Daily
repeat-weekdays = Every weekday
repeat-weekly = Weekly
repeat-monthly = Monthly (same day)
repeat-monthly-last = Monthly (last day)
repeat-yearly = Yearly
repeat-interval = Every
repeat-unit = { $unit ->
    [day] { $n ->
        [one] day
       *[other] days
    }
    [week] { $n ->
        [one] week
       *[other] weeks
    }
    [month] { $n ->
        [one] month
       *[other] months
    }
   *[year] { $n ->
        [one] year
       *[other] years
    }
}
repeat-needs-due = Set a due date first: a repeating task needs one.
repeat-apply = Apply repeat

## Week days (Monday first)
wd-mo = Mo
wd-tu = Tu
wd-we = We
wd-th = Th
wd-fr = Fr
wd-sa = Sa
wd-su = Su

## Actions
action-save = Save
action-cancel = Cancel
action-delete = Delete
action-delete-confirm = Delete this task and its history?
action-done = Done
action-snooze-15 = +15 min
action-snooze-60 = +1 hour
action-snooze-tomorrow = Tomorrow
action-open = Open
action-dismiss = Dismiss
action-set-status = Status
action-set-priority = Priority
action-close = Close

## Notifications
notify-due = Due now
notify-pre = Due in { $min } min
notify-repeat = Still not done (reminder { $n })
notify-returned = Back to "To do"
notify-summary-title = { $n ->
    [one] { $n } task became overdue while Tasker was not running
   *[other] { $n } tasks became overdue while Tasker was not running
}
reminder-counter = { $i } of { $n }

## Overdue counter (title bar and tray)
overdue-count = { $n ->
    [one] { $n } overdue
   *[other] { $n } overdue
}

## Tray
tray-show = Show Tasker
tray-add = New task
tray-quit = Quit

## Settings
settings-language = Language
settings-language-system = System language
settings-serbian-script = Serbian script
settings-script-latin = Latin
settings-script-cyrillic = Cyrillic
settings-first-day = First day of week
settings-autostart = Start with the system (minimized)
settings-autostart-windows = Windows can also turn this off: Settings → Apps → Startup.
settings-autostart-open = Open
settings-autostart-blocked = Starting with Windows is turned off in Windows settings. Turn “Tasks schedule” on in Settings → Apps → Startup.
settings-pre-remind = Early reminder
settings-pre-remind-minutes = minutes before the due time
settings-repeat-every = Repeat an ignored notification every
settings-repeat-max = times at most
settings-minutes = min
settings-hotkey = Global hotkey for a new task
settings-hotkey-unavailable = Global hotkeys are not available in this session (Wayland). Bind "tasker --add" to a shortcut in your desktop settings instead.
settings-hotkey-invalid = Unknown key combination. Example: ctrl+alt+KeyN
settings-close-exits = Closing the window quits the app
settings-data = Data
settings-export = Export to JSON
settings-import = Import from JSON
settings-import-path = Path to a Tasker JSON export
settings-import-confirm = Import replaces ALL current tasks. A backup is made first.
settings-backup-now = Back up now
settings-open-folder = Open data folder
settings-exported = Exported to { $path }
settings-imported = { $n ->
    [one] Imported { $n } task.
   *[other] Imported { $n } tasks.
}
settings-backed-up = Backup written to { $path }
settings-error = Error: { $msg }

## Database problems
db-broken-title = The task database cannot be opened
db-broken-text = The file may be damaged: { $msg }
db-restore = Restore the latest backup ({ $file })
db-start-empty = Start with an empty database (the damaged file is kept next to it)
db-no-backup = No backups found.

## History
event-created = created
event-edited = edited
event-status = status
event-due = due date
event-priority = priority
event-occurrence_done = occurrence done, next one

## Settings (2)
settings-week-monday = Monday
settings-week-sunday = Sunday
settings-no-tray = No system tray here: a closed window keeps Tasker running in the background; start Tasker again to show it.

## Text field menu
edit-cut = Cut
edit-copy = Copy
edit-paste = Paste
edit-select-all = Select all

## Startup errors
error-no-opengl = Tasker cannot open its window: the graphics driver does not support OpenGL 2.0 or newer. Update the graphics driver; in a virtual machine or over Remote Desktop enable 3D acceleration. Details: { $msg }
error-window = Tasker cannot open its window. Details: { $msg }

## Quick-add keywords (comma-separated, lower case; "-" = none)
kw-today = today
kw-tomorrow = tomorrow, tmr
kw-in = in
kw-after = -
kw-minutes = m, min, mins, minute, minutes
kw-hours = h, hr, hrs, hour, hours
kw-days = d, day, days
