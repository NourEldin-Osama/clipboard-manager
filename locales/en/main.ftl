### Clipboard Manager: every text of the window, in English.
### English is also the fallback: a text missing in another language shows in
### English. Keys say what a text is for, starting with the part of the window
### it belongs to. docs/TRANSLATING.md explains how to add a language.

## Times and dates

# A 12-hour clock time, such as "2:05 PM".
time-clock-am = { $time } AM
time-clock-pm = { $time } PM
time-just-now = Just now
time-minutes-ago =
    { $count ->
        [one] 1 minute ago
       *[other] { $count } minutes ago
    }
time-hours-ago =
    { $count ->
        [one] 1 hour ago
       *[other] { $count } hours ago
    }
time-today-at = Today at { $time }
time-yesterday-at = Yesterday at { $time }
# $date is a whole date, such as "Monday 14 Oct 2026".
time-date-at = { $date } at { $time }
date-day-month = { $day } { $month }
date-day-month-year = { $day } { $month } { $year }
date-weekday-date = { $weekday } { $date }
weekday-mon = Monday
weekday-tue = Tuesday
weekday-wed = Wednesday
weekday-thu = Thursday
weekday-fri = Friday
weekday-sat = Saturday
weekday-sun = Sunday
month-jan = Jan
month-feb = Feb
month-mar = Mar
month-apr = Apr
month-may = May
month-jun = Jun
month-jul = Jul
month-aug = Aug
month-sep = Sep
month-oct = Oct
month-nov = Nov
month-dec = Dec

## Day headers in the list, shown in capitals

group-pinned = Pinned
group-today = Today
group-yesterday = Yesterday
group-this-week = This week
group-this-month = This month
group-older = Older

## Names: sort orders, views, filters, item kinds, search modes

sort-best-match = Best match
sort-recent = Recent
sort-oldest = Oldest
sort-a-to-z = A to Z
sort-most-used = Most used
view-grid = Grid
view-list = List
view-detail = Detail
filter-all = All
filter-text = Text
filter-links = Links
filter-images = Images
filter-files = Files
filter-pinned = Pinned
filter-programs = Programs
filter-programs-all = All programs
filter-programs-count =
    { $count ->
        [one] { $count } program
       *[other] { $count } programs
    }
filter-programs-tip = Show only the copies from the programs you pick
filter-programs-search = Search the programs
filter-programs-none-match = No programs match
filter-program-none = No program
kind-text = Text
kind-link = Link
kind-image = Image
kind-files = Files
item-image = Image
search-mode-smart = Smart
search-mode-meaning = Meaning
search-mode-words = Exact words
search-mode-smart-help = Exact words and similar meanings together (recommended)
search-mode-meaning-help = Only by meaning: "trip" finds "flight to Jeddah"
search-mode-words-help = Only items containing the words you type
top-sort-by = Sort by
top-sort-by-heading = Sort by
top-results =
    { $count ->
        [one] 1 result
       *[other] { $count } results
    }
list-show-weaker =
    { $count ->
        [one] Show 1 weaker match
       *[other] Show { $count } weaker matches
    }
list-hide-weaker =
    { $count ->
        [one] Hide 1 weaker match
       *[other] Hide { $count } weaker matches
    }
list-empty-title = Your clipboard history will appear here
list-empty-help =
    Copy anything, or drop files here.
    Press { $key } anywhere to pick a copy and paste it.
list-empty-help-no-key =
    Copy anything, or drop files here.
    Open this window over another program to pick a copy and paste it.
list-no-matches = No matches for “{ $query }”
list-clear-search = Clear the search
list-set-up-meaning = Set up search by meaning
popup-open-window = Open the full window
popup-close = Close
popup-key-paste = paste
popup-key-copy = copy
popup-key-plain = as text
popup-key-clear = clear search
popup-key-save = save
popup-key-cancel = cancel
popup-key-quick = quick paste
popup-key-all = all shortcuts
quick-paste-keys = Ctrl+1 to 9
list-try-smart = Try “Smart” search instead
list-try-other-words = Try fewer or different words.
list-search-all-not-text = Search all items, not just text
list-search-all-not-links = Search all items, not just links
list-search-all-not-images = Search all items, not just images
list-search-all-not-files = Search all items, not just files
list-search-all-not-pinned = Search all items, not just pinned ones
list-search-all-tags = Search all items, not just #{ $tag }
list-show-all-programs = Show the copies from every program
list-none-yet = Nothing here yet
list-none-yet-text = No text yet
list-none-yet-links = No links yet
list-none-yet-images = No images yet
list-none-yet-files = No files yet
list-none-yet-pinned = No pinned items yet

## Main window

top-settings = Settings
top-add = Add
top-add-files-tip = Write a new text, or add files or a folder to search (you can also drop them on the window)
top-new-text = New text…
top-add-files = Add files…
top-add-folder = Add a folder…
top-details-pane = Details pane
search-hint-images = Search text and images by meaning…
search-hint-meaning = Search by words or meaning…
search-hint = Search your clipboard…
search-hint-short = Search…
search-clear = Clear (Esc)
tags-show-all = Show all tags again
tags-filter-tip = Only items with this tag · right-click for more
tags-remove-everywhere =
    { $count ->
        [one] Remove #{ $tag } from 1 item
       *[other] Remove #{ $tag } from all { $count } items
    }
tags-more =
    { $count ->
        [one] +1 tag
       *[other] +{ $count } tags
    }
tags-search = Search the tags
tags-none-match = No tags match
tags-chip = # { $tag }
tags-add-one = + { $tag }
tags-with-count = { $tag }   { $count }
update-version-label = { $version } (build { $build })
update-available = Version { $version } is available
update-verifying = Checking the download of version { $version }…
update-downloading = Downloading version { $version }…
update-failed = Update failed: { $error }
update-failed-title = Update failed
update-progress = { $done } / { $total } MB
download-retrying =
    { $seconds ->
        [one] Connection lost. Trying again in 1 second…
       *[other] Connection lost. Trying again in { $seconds } seconds…
    }
update-skip = Skip this version
update-download = Download
update-restart = Restart to update
update-try-again = Try again
update-whats-new = What's new
common-cancel = Cancel
status-model-loading = Loading search model…
status-model-unavailable = Search model unavailable · fix in Settings
status-model-failing = Search server isn't working · Try again
status-model-failing-tip = Searching by meaning fails now. The app tries again by itself; click to try now.
status-model-words-only = Words only
status-model-tip = Search model: click to change
status-model-on = Search by meaning is on
status-model-none = Words only · add a search model
status-model-tip-named = Search model: { $model } on { $server }. Click to change.
status-indexing = Indexing · { $done } of { $total }
status-adding-files = Adding files · { $count } added
status-backup-saving = Saving the backup · { $done } of { $total }
status-backup-checking = Checking the backup…
status-backup-restoring = Restoring the backup · { $done } of { $total }
status-pause-recording = Pause recording
status-resume-recording = Resume recording
status-pause = Pause
status-resume = Resume
status-recording-stopped = Recording stopped · Start again
status-recording-stopped-tip = Recording stopped after repeated errors. Click to start it again.
status-shortcut-taken = Shortcut { $keys } is used by another app
status-open-shortcut-settings = Open the shortcut settings
status-dismiss-error = Click to dismiss
status-key-paste = paste
status-key-copy = copy
status-key-all = all shortcuts
list-drop-files = Drop to add to your searchable library
item-files-count =
    { $count ->
        [one] 1 file
       *[other] { $count } files
    }
item-empty = (empty)
item-color = Color · { $value }
item-by-meaning = By meaning
item-by-meaning-tip = Similar in meaning to your search
# Over the number on each of several selected items.
item-turn-tip = Pasted in the order of the numbers. To make an item the last, Ctrl+click it twice.
item-delete = Delete
item-pin = Pin
item-unpin = Unpin
item-copy = Copy
item-give-name = Add a name
item-rename = Rename
# The small window over other programs with the items to paste one after
# another. The key's name comes before order-next, as in "Alt+B pastes the
# next one".
order-window-title = Clipboard Manager: paste in order
order-title = Paste in order
order-count = { $place } of { $total }
order-close = Stop pasting in order
order-next = pastes the next one
order-click = Click an item to paste it
order-key-taken = Another program uses { $keys }. Click an item
order-done = All pasted
# Said by screen readers for an item that was pasted, or couldn't be.
order-pasted = { $name }, pasted
order-only-copied = { $name }, copied but not pasted
new-text-title = New text
new-text-close = Close
new-text-text = Text
new-text-pinned = Pinned, so it always stays
item-name = Name
item-name-hint = A name to find it by
item-name-keys = Enter saves, Esc cancels. An empty name removes it.
item-open-details = Open details
item-paste-into = Paste into { $app }
item-paste = Paste
item-paste-unavailable = Open this window with your shortcut from another program to paste into it
item-paste-plain = Paste as plain text
item-copy-only = Copy only
item-copy-plain = Copy as plain text
item-copy-image-text = Copy its text
item-paste-image-text = Paste its text
item-view-full-screen = View full screen
item-open-in-photos = Open in Photos
item-ignore-app = Never record from this program…
item-menu = Actions
item-paste-group =
    { $count ->
        [one] Paste 1 item
       *[other] Paste { $count } items together
    }
item-paste-order =
    { $count ->
        [one] Paste 1 item in order
       *[other] Paste { $count } items in order
    }
item-copy-group =
    { $count ->
        [one] Copy 1 item
       *[other] Copy { $count } items together
    }
item-pin-group =
    { $count ->
        [one] Pin 1 item
       *[other] Pin { $count } items
    }
item-unpin-group =
    { $count ->
        [one] Unpin 1 item
       *[other] Unpin { $count } items
    }
item-tag-group =
    { $count ->
        [one] Add a tag to 1 item
       *[other] Add a tag to { $count } items
    }
item-delete-group =
    { $count ->
        [one] Delete 1 item
       *[other] Delete { $count } items
    }
group-selected =
    { $count ->
        [one] 1 selected
       *[other] { $count } selected
    }
group-pin = Pin
group-unpin = Unpin
group-paste = Paste together
group-tag = Add a tag
group-order = Paste in order
group-copy = Copy together
group-paste-tip = Paste together, in the order of the numbers
group-copy-tip = Copy together, in the order of the numbers
group-delete = Delete
group-clear = Clear the selection
keys-sheet-title = Keyboard shortcuts
keys-sheet-close = Close
keys-sheet-search = Search shortcuts
keys-sheet-nothing = No shortcut has these words
keys-sheet-change = Change
keys-sheet-change-tip = Change the shortcuts in Settings
keys-group-everywhere = Anywhere in Windows
keys-group-paste = Paste and copy
keys-group-item = The selected item
keys-group-move = Move and select
keys-group-window = This window
# What each key does, in a few words: the group's title says the rest.
keys-open-popup = Open the quick popup
keys-open-window = Open the full window
keys-skip-next = Don't record the next copy
keys-paste-next = Paste the next in order
keys-paste = Paste
keys-paste-plain = Paste as plain text
keys-copy-only = Copy only
keys-quick-paste = Paste one of the first nine
keys-pin = Pin or unpin
keys-name = Give it a name
keys-tag = Add a tag
keys-details = Open details
keys-menu = Open its menu
keys-delete = Delete
keys-delete-alone = Delete, with an empty search
keys-undo-delete = Undo a delete
keys-full-screen = Image full screen
keys-move = Up or down
keys-move-grid = Between cards
keys-kinds = Show one kind
keys-select-one = Select one more
keys-select-up-to = Select up to there
keys-select-next = Select the next too
keys-select-all = Select all
keys-new-text = Write a new text
keys-view = Switch the view
keys-close-messages = Close all messages
keys-back = Go back, or hide
keys-this-sheet = Show the shortcuts
viewer-previous = Previous image
viewer-next = Next image
viewer-close = Close full screen
viewer-image-missing = The image file is missing.
viewer-count = { $at } of { $count }
checklist-title = Get started
checklist-copy = Copy something in any program
checklist-paste = Press { $keys } in another program, then paste an item
checklist-paste-no-key = Open this window over another program, then paste an item
checklist-pin = Pin an item, so it stays at the top
checklist-start-at-sign-in = Start when you sign in to Windows
checklist-win-v = Make Win+V open this app, not Windows' own history
checklist-meaning = Turn on search by meaning (optional)
checklist-set-up = Set up
checklist-meaning-found = Turn on search by meaning with { $server } on this PC
checklist-turn-on = Turn on
checklist-close = Close the checklist
whats-new-title = What's new in { $version }
whats-new-close = Close
licenses-title = Languages for code colour
licenses-close = Close
hint-with-keys = { $action } ({ $keys })
details-only-this-tag = Show only items with this tag
details-remove-tag = Remove tag
details-tag-hint = tag, another…
details-add-tag = Add a tag
details-tag = Tag
details-add-tag-tip = Add a tag
details-add-name = Add a name
details-add-name-tip = Give it a name to find it by
details-close = Close details (Esc)
details-pinned = Pinned
details-from-files = from your files
details-formatted = with formatting
details-copied-from = from { $app }
details-delete = Delete
details-unpin = Unpin
details-pin-keep = Pin: keep forever
details-save-image = Save image as…
details-view-full-screen = View full screen
details-open-in-photos = Open in Photos
details-show-in-folder = Show in folder
details-open-in-browser = Open in browser
details-more-ways = More ways to paste or copy
# Other shapes of a text, in the menu beside Paste. Each name is written in
# the shape it gives, where the language has capital letters.
item-shape-upper = UPPER CASE
item-shape-lower = lower case
item-shape-one-line = On one line
item-shape-json = Tidy JSON
item-shape-lines =
    { $count ->
        [one] 1 line
       *[other] { $count } lines
    }
item-shape-count =
    { $count ->
        [one] 1 match
       *[other] { $count } matches
    }
group-format-convert = Format & Convert
group-cleanup = Cleanup
group-arabic = Arabic
group-lines-case = Lines & Case
group-smart = Smart Detected
group-developer = Developer
group-link-clean = Clean & Open
group-link-copy-as = Other forms
group-image-copy = Other forms
group-image-export = Optimize & Read
group-file-paths = Paths
group-file-actions = Open & Read
combine-toggle = Combine
combine-toggle-hint = Tick several actions and get one result. Shift+click on an action does the same.
combine-copy-result = Copy result ({ $count })
combine-paste-result = Paste result ({ $count })
combine-empty-result = These transforms leave nothing to copy
combine-save-preset = Save preset
combine-reset = Reset
menu-filter-hint = Filter actions…
menu-filter-empty = No matching actions
# Other words the menu's search finds an action by. They are never shown.
menu-words-join-comma = combine with commas
menu-words-escape-json = convert to JSON text
menu-words-unescape-json = restore JSON text
menu-words-url-no-query = link without parameters
menu-no-result = This one runs right away and has no preview.
group-presets = Saved Presets
preset-steps =
    { $count ->
        [one] 1 step
       *[other] { $count } steps
    }
preset-delete = Delete preset
preset-name-hint = Preset name…
item-append-newest = Append to newest clip
item-paste-keystrokes = Type as keystrokes
item-show-qr = Show QR code
qr-modal-title = Scan QR code
editor-find-replace = Find & replace
editor-find-hint = Find…
editor-replace-hint = Replace with…
editor-regex = Regex
editor-replace-all = Replace all
item-shape-numbered-list = Numbered list (1. 2. 3.)
item-shape-join-comma = Join with comma
item-shape-quote-lines = Quote each line
item-shape-reverse-lines = Reverse lines
item-shape-count-dupes = Count duplicates
# Names with $does: "paste" while a click on the action pastes into another
# program, "copy" while it only copies.
item-shape-sha256 =
    { $does ->
        [paste] Paste SHA-256 hash
       *[copy] Copy SHA-256 hash
    }
item-shape-inspect-uuid = Inspect UUID / ULID
item-shape-explain-cron = Explain Cron schedule
item-shape-curl-json = Convert cURL to JSON
item-shape-table-md = Convert to Markdown table
item-shape-table-json = Convert table to JSON
item-shape-mask-secrets = Mask secrets & emails
item-shape-url-path =
    { $does ->
        [paste] Paste path only
       *[copy] Copy path only
    }
item-shape-url-curl =
    { $does ->
        [paste] Paste as cURL
       *[copy] Copy as cURL
    }
item-shape-url-defang = Defang URL (safe share)
item-shape-url-refang = Restore defanged URL
item-image-copy-markdown =
    { $does ->
        [paste] Paste as Markdown image
       *[copy] Copy as Markdown image
    }
item-image-copy-webp = Copy as WebP
item-image-trim-borders = Trim outer borders
item-image-strip-exif = Strip EXIF & metadata
item-file-copy-wsl =
    { $does ->
        [paste] Paste WSL path
       *[copy] Copy WSL path
    }
item-file-open-editor = Open in { $editor }
item-file-copy-hash =
    { $does ->
        [paste] Paste SHA-256 hash
       *[copy] Copy SHA-256 hash
    }
item-file-copy-meta =
    { $does ->
        [paste] Paste file info
       *[copy] Copy file info
    }
item-meta-folder = Folder
item-shape-minify-json = Minify JSON
item-shape-json-yaml =
    { $does ->
        [paste] Paste as YAML
       *[copy] Copy as YAML
    }
item-shape-code-block =
    { $does ->
        [paste] Paste as Markdown code block
       *[copy] Copy as Markdown code block
    }
item-shape-code-block-short =
    { $does ->
        [paste] Paste as code block
       *[copy] Copy as code block
    }
item-shape-escape-json = Escape JSON string
item-shape-unescape-json = Unescape string
item-shape-encode-base64 = Encode Base64
item-shape-decode-base64 = Decode Base64
item-shape-decode-jwt = Decode JWT payload
item-shape-unix-date = Convert Unix timestamp
item-shape-color-hsl =
    { $does ->
        [paste] Paste as HSL
       *[copy] Copy as HSL
    }
item-shape-extract-urls = Extract links
item-shape-extract-emails = Extract emails
item-shape-collapse-spaces = Collapse spaces
item-shape-remove-empty = Remove empty lines
item-shape-strip-html = Strip HTML tags
item-shape-normalize-arabic = Normalize Arabic
item-shape-remove-tashkeel = Remove tashkeel
item-shape-digits-latin = Digits ١٢٣ → 123
item-shape-digits-arabic = Digits 123 → ١٢٣
item-shape-dedupe-lines = Remove duplicate lines
item-shape-sort-lines = Sort lines A→Z
item-shape-bullet-list = Bullet list (- )
item-shape-title = Title Case
item-shape-camel = camelCase
item-shape-snake = snake_case
item-shape-kebab = kebab-case
item-shape-clean-url = Clean tracking params
item-shape-clean-url-short = Clean URL
item-shape-url-no-query =
    { $does ->
        [paste] Paste without query
       *[copy] Copy without query
    }
item-shape-url-decode = Decode URL
item-open-link-private = Open in private window
item-shape-url-domain =
    { $does ->
        [paste] Paste domain only
       *[copy] Copy domain only
    }
item-shape-url-markdown =
    { $does ->
        [paste] Paste as Markdown link
       *[copy] Copy as Markdown link
    }
item-shape-url-html =
    { $does ->
        [paste] Paste as HTML link
       *[copy] Copy as HTML link
    }
item-shape-url-query-json = Query params as JSON
item-image-copy-file = Copy as file
item-image-copy-base64 =
    { $does ->
        [paste] Paste as Base64 Data URL
       *[copy] Copy as Base64 Data URL
    }
item-image-copy-base64-short =
    { $does ->
        [paste] Paste Base64
       *[copy] Copy Base64
    }
item-image-copy-jpeg = Copy compressed JPEG
item-image-copy-resized =
    { $does ->
        [paste] Paste half size (≤1280px)
       *[copy] Copy half size (≤1280px)
    }
item-image-rotate-90 =
    { $does ->
        [paste] Paste rotated 90°
       *[copy] Copy rotated 90°
    }
item-image-read-again = Read text again
item-file-copy-path =
    { $does ->
        [paste] Paste path
       *[copy] Copy path
    }
item-file-copy-paths =
    { $does ->
        [paste] Paste paths
       *[copy] Copy paths
    }
item-file-copy-quoted =
    { $does ->
        [paste] Paste quoted path
       *[copy] Copy quoted path
    }
item-file-copy-slashes =
    { $does ->
        [paste] Paste with forward slashes
       *[copy] Copy with forward slashes
    }
item-file-copy-names =
    { $does ->
        [paste]
            { $count ->
                [one] Paste file name
               *[other] Paste file names
            }
       *[copy]
            { $count ->
                [one] Copy file name
               *[other] Copy file names
            }
    }
item-file-open = Open file
item-file-open-terminal = Open in Terminal
item-file-copy-contents =
    { $does ->
        [paste] Paste file contents
       *[copy] Copy file contents
    }
item-path-open-explorer = Open in Explorer
item-path-reveal-explorer = Reveal in Explorer
details-code-lines =
    { $count ->
        [one] 1 line of code
       *[other] { $count } lines of code
    }
details-characters =
    { $count ->
        [one] 1 character
       *[other] { $count } characters
    }
details-words =
    { $count ->
        [one] 1 word
       *[other] { $count } words
    }
details-image-size = { $size } px
details-no-text = no text found
details-reading-text = reading text…
details-read-failed = couldn't read the text
details-read-again = Try again
details-image-missing = The image file is missing.
details-text-in-image = Text in image
details-select-an-item = Select an item to see it here
details-nothing-to-show = Nothing to show
details-keys-to-start =
    { $count ->
        [one] One key is enough to start
        [3] Three keys are enough to start
       *[other] { $count } keys are enough to start
    }
details-key-open = open the popup in any program
details-key-open-window = open this window in any program
details-key-paste = paste
details-key-all = all shortcuts
shortcut-needs-modifier-global = Add Ctrl, Alt, Shift or Win
shortcut-needs-modifier = Add Ctrl, Alt or Shift
shortcut-press-keys = Press keys…
shortcut-off = Off · click to set
shortcut-recording-tip = Press the new keys · Backspace turns it off · Esc cancels
shortcut-click-to-set = Click, then press the new keys
toast-save-anyway = Save anyway
toast-show = Show
toast-skip-next = Next copy won't be saved
toast-history-almost-full = Your history is 90% full: { $used } of { $limit }. When it's full, the oldest go first.
toast-history-change-limit = Change the limit
toast-undo = Undo
toast-close = Close
# The button under two or more messages.
toast-close-all = Close all ({ $count })
toast-images-refused = The search server doesn't take images, so they are found by their text.
toast-images-off = Turn off Send images
toast-studio-elsewhere = Unsloth Studio runs at { $address }, not at the address saved for it.
toast-use-studio-address = Use this address
toast-studio-address-used = Unsloth Studio's address is saved: { $address }
toast-images-turned-off = Send images is off for this model.

## Settings

settings-page-general = General
settings-page-search = AI & Search
settings-page-servers = Servers
settings-page-privacy = Privacy
settings-page-about = About
settings-page-clipboard = Clipboard
settings-page-shortcuts = Shortcuts and pasting
settings-page-appearance = Appearance
app-title = Clipboard Manager
settings-back = Back (Esc)
settings-title = Settings
settings-saved-automatically = Changes are saved automatically
settings-back-to-default = Back to default
settings-browse = Browse…
settings-filter-matching = Matching files
settings-filter-all = All files
settings-language-and-time = Language and time
settings-start-and-tray = Start and tray
settings-language = Language
settings-language-hint = Menus, buttons and messages
settings-time-format = Time format
settings-time-format-hint = Times in the list and details, such as 14:30 or 2:30 PM
settings-time-24h = 24-hour
settings-time-12h = 12-hour
settings-start-at-sign-in = Start when you sign in
settings-start-at-sign-in-hint = Opens the app in the background each time you sign in to Windows
settings-tray = Keep running in the system tray
settings-tray-hint = Shows an icon in the system tray, near the clock
settings-tray-help = Closing or minimising the window hides it there and history keeps recording. Click the icon to open; right-click it to quit. With Start when you sign in also on, the app starts hidden in the tray.
settings-startup-note = The app starts hidden in the tray.
settings-updates = Updates
settings-update-check = Check for updates automatically
settings-update-check-hint = Looks for a new version when the app starts and once a day
settings-update-check-help = Only the version file on GitHub is fetched; nothing about you or your clipboard is sent.
settings-update-download = Download updates automatically
settings-update-download-hint = New versions download in the background and install when you quit; when off, you're asked first
settings-version = Version
settings-version-hint = Every download is checked against this app's signing key before it's installed
settings-check-now = Check now
settings-update-checking = Checking…
settings-update-current = You're up to date
update-ready = Version { $version } is ready
update-ready-detail = Restart to update, or it installs when you quit.
settings-updates-off-dev = Updates are off in development builds
update-development-build = { $version } (development build)
settings-look = Look
settings-theme = Theme
settings-theme-hint = System follows your Windows light/dark setting
settings-theme-system = System
settings-theme-light = Light
settings-theme-dark = Dark
settings-dark-panels = Dark panels
settings-dark-panels-hint = In the dark theme, the details pane, cards and menus: darker than the window, or lighter
settings-dark-panels-darker = Darker
settings-dark-panels-lighter = Lighter
settings-accent = Accent colour
settings-accent-hint = Used for selection, buttons and highlights
settings-code-colors = Code in colour
settings-code-colors-hint = Shows keywords, text, numbers and comments in code each in its own colour
accent-indigo = Indigo
accent-sky = Sky
accent-emerald = Emerald
accent-amber = Amber
accent-rose = Rose
settings-list = List
settings-layout = Layout
settings-layout-hint = Grid shows cards, List shows rows, Detail keeps the selected item beside the list
settings-density = Density
settings-density-hint = Compact fits more items on screen by hiding the second line
settings-density-comfortable = Comfortable
settings-density-compact = Compact
settings-card-height = Card height
settings-card-height-hint = How tall the cards of the grid are
settings-card-height-same = All the same
settings-card-height-fit = Fit the content
settings-pinned-on-top = Pinned on top
settings-pinned-on-top-hint = Pinned items come first while you browse; search results keep their own order
settings-group-by-day = Group by day
settings-group-by-day-hint = Show Pinned, Today, Yesterday… headers while browsing (not while searching)
settings-recording = Recording
settings-how-long = How long items stay
settings-record = Record clipboard history
settings-record-hint = Save everything you copy
settings-skip-secrets = Skip passwords and API keys
settings-skip-secrets-hint = Don't save copies that look like a password, API key, token or private key
note-title = Clipboard Manager note
settings-screen-notes = Notes on the screen
settings-screen-notes-hint = A note at the corner of the screen when a copy isn't saved, or the next one won't be
settings-screen-notes-help = It never takes the keyboard, and stays quiet while a full-screen program or a presentation runs. Click it to open the window, or close it with its close button.
settings-never-kept = Never kept
settings-skip-next = Don't record the next copy
settings-skip-next-hint = Press this key before you copy something you don't want kept, such as a password
settings-change-key = Change
settings-data-goes = Where your data goes
settings-data-history = Your history
settings-data-history-encrypted = Encrypted on this PC
settings-data-history-local = On this PC
settings-data-search = Search by meaning
settings-data-reader = Text in images
settings-data-updates = Update check
settings-data-off = Off
settings-data-on-pc = Stays on this PC
settings-data-sent = Sent to { $host }
settings-data-windows = Read by Windows on this PC
settings-data-updates-on = Downloads only the version file, from GitHub
settings-backup = Backup
settings-backup-file = Your history in one file
settings-backup-file-hint = Every item with its tags, pins and pictures, locked with a password. Settings and API keys are left out.
settings-backup-export = Export a backup…
settings-backup-import = Import a backup…
settings-backup-saving = Saving the backup · { $done } of { $total }
settings-backup-stop = Stop
settings-backup-checking = Checking the backup…
settings-backup-restoring = Restoring the backup · { $done } of { $total }
settings-pasting = Pasting
settings-reset-section = Reset
settings-merge-duplicates = Merge duplicate copies
settings-merge-duplicates-hint = Copying something you already have moves it to the top instead of adding it again
settings-merge-trimmed = Merge copies that differ only in spaces around text
settings-merge-trimmed-hint = For example, the same text with an extra space or blank line before or after it
settings-trim-copied = Trim spaces around text
settings-trim-copied-hint = When the app copies or pastes an item, the spaces and blank lines before and after its text are left out
settings-remove-markdown = Remove Markdown marks
settings-remove-markdown-hint = When the app copies or pastes a text, headings, bold, links and other Markdown marks become plain text
settings-remove-markdown-help = The history keeps every item as you copied it. Marks inside code stay, and tables stay as they are.
settings-clean-ctrl-v = Clean what Ctrl+V pastes too
settings-clean-ctrl-v-hint = Ctrl+V in any program pastes your last copy cleaned in the ways you turned on above
settings-clean-ctrl-v-help = Code stays as you copied it, and a copy with formatting keeps it unless it has Markdown marks. Paste in a right-click menu pastes the copy as it was until the first Ctrl+V.
settings-marks-to-remove = Marks to remove
settings-mark-headings = Headings
settings-mark-bold-and-italic = Bold and italic
settings-mark-crossed-out = Crossed-out text
settings-mark-code = Code
settings-mark-links-and-images = Links and images
settings-mark-list-bullets = List bullets
settings-mark-quotes = Quotes
settings-mark-divider-lines = Divider lines
settings-reader-prompt = Prompt
settings-reader-prompt-hint = What the model is asked with each image
settings-reader-prompt-help = Every model gets the same prompt at first, and you can change it. A model may read better with the words its model card gives, such as "OCR:" for PaddleOCR-VL.
settings-reader-send-question = Send the images you copy to { $host } to be read? This server is not on this PC.
settings-hide-window = Hide the window
settings-hide-window-hint = After you copy an item, the window hides so you can paste it yourself. When the app pastes for you, the window always hides.
settings-keep-up-to = Keep up to
settings-keep-up-to-hint = When there are more, the oldest are deleted
settings-keep-up-to-help = Pinned, tagged and named items, and files you added, are never deleted.
settings-history-items = { $size } items
settings-delete-older = Delete items older than
settings-delete-older-hint = Deletes items older than the time you choose
settings-delete-older-help = Off unless you choose a time. Older items are deleted when you leave Settings, then every hour. Pinned, tagged and named items, and files you added, are never deleted.
settings-age-off = Off
settings-age-day = 1 day
settings-age-week = 1 week
settings-age-month = 1 month
settings-age-three-months = 3 months
settings-age-year = 1 year
settings-age-days =
    { $count ->
        [one] 1 day
       *[other] { $count } days
    }
settings-rules = Rules
settings-rules-help = Copies a rule matches are not recorded. A program is its file name, such as chrome.exe; leave it empty for every program. Leave the pattern empty to skip everything from the program.
settings-rule-program = Program
settings-rule-pattern = Pattern
settings-rule-regex = Regular expression
settings-rule-regex-help = Off: * stands for any text and ? for one character, and the pattern must match the whole copy, so *word* finds a word anywhere. On: a regular expression, found anywhere in the copy.
settings-rule-delete = Delete this rule
settings-rule-add = Add a rule
settings-rule-programs-title = Programs in your history
settings-rule-add-other = A text pattern, or another program
settings-rule-search = Search the programs
settings-rule-none-match = No programs match
settings-rule-needs = Give a program, a pattern, or both. Until then this rule does nothing.
settings-rule-bad-pattern = This regular expression can't be used, so the rule does nothing: { $error }
settings-licenses = Licenses
settings-code-licenses = Languages for code colour
settings-code-licenses-hint = Code in copies is coloured with bat's languages: who made them, and their licenses
settings-storage = Storage
settings-data-folder = Data folder
settings-data-folder-hint = History, images, models and settings are stored here, on this PC only
settings-open = Open
settings-log-file = Log file
settings-log-file-hint = A record of what the app did in this session; attach it when you report a problem
settings-bug-report = Bug report
settings-bug-report-hint = Copies the version, Windows' version, your settings without addresses or keys, and the log's last lines
settings-bug-report-copy = Copy details
settings-show = Show
settings-stored = Stored
settings-stored-counts =
    { $count ->
        [one] 1 item
       *[other] { $count } items
    } · { $images ->
        [one] 1 image
       *[other] { $images } images
    } · { $pinned } pinned
settings-clear-history = Clear clipboard history
settings-clear-history-hint = Deletes copied items; pinned, tagged and named items, and files you added, stay
settings-delete-items =
    { $count ->
        [one] Delete 1 item
       *[other] Delete { $count } items
    }
settings-clear = Clear…
settings-reset-all = Reset all settings
settings-reset-all-hint = Puts every setting back to its default. Your saved servers and rules stay
settings-reset-everything = Reset everything
settings-reset = Reset…
settings-strictness-any = Anything related
settings-strictness-close = Close
settings-strictness-very-close = Very close
settings-strictness-custom = Custom ({ $value })
settings-search = Search
settings-search-mode = How search works
settings-search-mode-meaning-off = Finds the words you type; a small typo is fine
# The tip of the two ways that can't be chosen then.
settings-search-mode-needs-meaning = Needs search by meaning
settings-search-mode-help =
    Smart: finds items that contain your words and items that mean the same thing, merged into one list.
    Meaning: only by meaning (needs a search model).
    Exact words: only items containing what you type.
settings-strictness = How close the meaning must be
settings-strictness-hint = Stricter choices hide weaker matches; exact words always show
settings-meaning-section = Search by meaning
settings-meaning-switch = Use search by meaning
settings-advanced = Advanced
# The state of search by meaning: a word or two on a chip after the
# switch's name, then a gray line under the name.
settings-meaning-chip-ready = Ready
settings-meaning-ready = Finds items by what they mean
settings-meaning-chip-off = Off
settings-meaning-off = Search finds words only. Turn it on and “trip” also finds “flight to Jeddah”
settings-meaning-chip-loading = Loading
settings-meaning-loading = The search model is starting
settings-meaning-chip-not-set-up = Not set up
settings-meaning-none = No search model yet
settings-meaning-chip-not-working = Not working
settings-meaning-unavailable = Check the search model's server
# Nothing answers at the search server's address; the second one is for a
# server without a name.
settings-meaning-silent = { $server } isn't answering at { $host }. The app keeps trying.
settings-meaning-silent-unnamed = The server at { $host } isn't answering. The app keeps trying.
settings-meaning-server-settings = Server settings
settings-meaning-failing = The app can't use the server now; it tries again by itself
settings-read-chip-on = On
settings-read-not-yet = Reads the text in the next image you copy
settings-read-chip-working = Working
settings-read-works = Read the text in the last image
settings-read-failing = The last image could not be read
settings-try-again = Try again
# Said by screen readers with the switch: the chip's words, then the gray line.
settings-meaning-spoken = { $state }. { $line }
settings-read-section = Read text in images
settings-servers-section = Saved servers
settings-read-engine = Read by
settings-search-engine-help = Off: search by words only, plus the text found in images. On: a model on one of your servers, on this PC or another one, also finds items by meaning.
settings-read-engine-hint = Reads the words in screenshots and photos, so search finds them
settings-read-engine-help = Windows reads the languages installed in it, Arabic included when it is there. Your own server: a vision model on one of your servers.
settings-engine-off = Off
settings-engine-windows = Windows
settings-engine-server = Your own server
settings-model = Model
settings-search-model-hint = Applies at once; each model keeps its own search data, so going back is instant
settings-read-model-hint = Reads the text in images copied from now on; images already read keep their text
settings-model-choose = Choose a model
settings-model-on-server = { $model } · { $server }
settings-model-on-server-only = on the server
settings-found-title = Model programs on this PC
settings-found-running = { $server } is running on this PC
settings-found-search = Search
settings-found-use = Use
settings-found-add = Add
settings-found-needs-key = needs its API key
settings-program-installed = { $server } is installed
settings-program-not-running = Not running
# The tip of "Not running".
settings-program-waiting = Waiting for its server on port { $port }
settings-program-look = Look for { $server } on this PC
settings-program-off-note = The app does not look for its server
settings-program-llama-command = Start it with this command; it downloads a search model the first time. The app finds the server by itself.
settings-program-llama-command-read = Start it with this command; it downloads a reading model the first time. The app finds the server by itself.
settings-program-command = Start its server with this command. The app finds the server by itself.
settings-program-open = Open { $server }; the app finds its server by itself.
settings-programs-to-download = Other programs that run models
settings-program-download = Download
settings-program-guide = Guide
settings-program-vllm = Runs in Linux or WSL
settings-model-add-server = Add a server…
settings-model-show-all = Show all models
settings-model-show-fitting = Show only the models for this job
settings-model-none-read = No reading model yet. Add a server, then a reading model on it.
settings-read-off-note = Text in images is not read, so images are found only by meaning, when the search model takes images.
settings-read-windows-note = Uses the languages installed in Windows.
settings-servers-none = No servers yet. Add the server your models run on: llama.cpp, Ollama, LM Studio, vLLM, Unsloth, OpenRouter or another one.
settings-server-add = Add server
settings-server-edit = Edit
# A saved server's state, a chip after its name.
settings-server-connected = Connected
settings-server-silent = Not answering
settings-server-silent-in-use = In use, not answering
settings-server-needs-key = Needs its API key
settings-server-not-saved = Not saved
settings-server-discard = Discard
settings-server-models-count =
    { $count ->
        [one] 1 model
       *[other] { $count } models
    }
settings-server-back = Back to Servers
settings-server-add-title = Add server
settings-server-edit-title = Edit server
settings-server-kind = Type
server-kind-other = Other
settings-server-name = Name
settings-server-name-hint = What the menus and the status bar call this server
settings-server-test-connection = Test connection
settings-server-found =
    { $count ->
        [one] Connected · 1 model found
       *[other] Connected · { $count } models found
    }
settings-server-needed = needed
settings-server-models-section = Models
settings-server-no-models = No models yet. Add the ones you use on this server.
settings-model-add-search = Add a search model
settings-model-add-read = Add a reading model
settings-model-job-search = Search
settings-model-job-read = Read text
settings-model-open = Open the model's settings
settings-model-close = Close the model's settings
settings-model-remove = Remove this model
settings-model-test = Test
settings-model-test-help = Sends the model a short test text, and a test image if it reads text or Send images is on, and shows what comes back. Nothing from your history is sent.
settings-model-testing = Testing the model…
settings-model-test-search = Works · { $size } numbers per vector · { $seconds } s
settings-model-test-multi = Works · { $vectors } vectors of { $size } numbers · { $seconds } s
settings-model-test-read = Read: “{ $text }” · { $seconds } s
settings-model-test-images = Images work
settings-model-test-no-images = Doesn't take images: “{ $said }”. Turn off Send images.
settings-model-test-images-failed = The test image failed: { $error }
settings-model-on-the-server = Model on the server
settings-model-on-the-server-hint = The model's name on the server
settings-model-on-the-server-help = Pick one it lists, or type one it doesn't list. Leave it empty for the server's default model.
settings-model-name = Name in menus
settings-model-name-hint = A short name for the menus and the status bar; leave it empty to show the model's name
settings-model-fill = Fill in details
settings-model-fill-help = Looks the model up on models.dev, a public list of AI models, and fills in its name. The prompts and settings that well-known models need are filled in too. Nothing from your history is sent.
settings-model-fill-looking = Looking it up on models.dev…
settings-model-fill-found = models.dev: { $name }, takes up to { $tokens } tokens.
settings-model-fill-found-no-limit = models.dev: { $name }.
settings-model-fill-not-found = models.dev doesn't list this model.
settings-model-fill-server-name = models.dev doesn't list this model; the server calls it { $name }.
settings-model-fill-prompts = Filled in the prompts this model is trained with.
settings-model-fill-images = It takes images too: turn on “Send images” if your server takes them.
settings-model-fill-no-images = It doesn't take images, so it can't read the text in them.
settings-model-fill-needs-name = Type the model's name first.
settings-server-in-use-removed = A model in use is gone from this server: saving turns its job off.
settings-server-send-and-save = Send and save
settings-server-save = Save
settings-server-save-and-use = Save and use
settings-server-delete = Delete server
settings-server-delete-question = Delete { $name } and its models?
settings-server-delete-confirm = Delete
settings-server-delete-search-off = Search by meaning uses a model on this server, so it turns off.
settings-server-delete-read-windows = Text in images is read with a model on this server, so Windows reads it again.
settings-server-delete-read-off = Text in images is read with a model on this server, so reading turns off.
settings-server-needs-address = Type the server's address to save it.
settings-vector-all = Full
settings-server-address = Server address
settings-server-address-hint = The server's address, usually ending in /v1
settings-server-remote = What you copy is sent to { $host } to be indexed, because this server is not on this PC.
settings-server-remote-http = What you copy is sent to { $host } to be indexed, because this server is not on this PC. The address starts with http, so it travels without encryption.
settings-server-send-question = Send your whole history to { $host } to be indexed? This server is not on this PC.
settings-server-send = Send
settings-server-send-cancel = Cancel
settings-server-key = API key
settings-server-key-hint = Only if your server asks for one
settings-server-key-help = Sent as a Bearer token and stored only on this PC.
settings-server-hide-key = Hide key
settings-server-show-key = Show key
settings-server-private = Only providers that keep no data
settings-server-private-hint = OpenRouter sends your items only to providers that don't keep them or train on them
settings-server-private-help = Free models are served only by providers that may keep or train on what they get, so they need this off. Those providers may then keep the text and pictures you copy.
settings-copy-error = Copy the message
settings-copy-command = Copy the command
settings-server-optional = optional
settings-server-models = Models the server lists
settings-model-search = Search the models
settings-model-none-match = No models match
settings-server-default = Server default
settings-server-default-hint = default: { $model }
settings-server-checking = Checking the server…
settings-server-use-studio-address = Use Unsloth Studio's address
settings-server-query-prompt = Query prompt
settings-server-query-prompt-hint = Text put before what you search for (EmbeddingGemma: “task: search result | query: ”)
settings-server-none = none
settings-server-item-prompt = Item prompt
settings-server-item-prompt-hint = Text put before each item when it's indexed (EmbeddingGemma: “title: none | text: ”)
settings-server-vector-size = Vector size
settings-server-vector-size-hint = How many numbers of each vector to keep
settings-server-vector-size-help = Fewer use less memory and search faster, with slightly lower quality; only Matryoshka models such as EmbeddingGemma, nomic-embed and OpenAI's text-embedding-3 stay good when shortened. Test shows how many the model gives.
settings-server-images = Send images
settings-server-images-hint = Send copied images too, for models that understand images
settings-server-images-help = For example CLIP, SigLIP, BiUltraVBERT, or EmbeddingGemma 2 with its mmproj file, on a server that takes images. Otherwise images are found by the text in them.
settings-server-hf = Or a Hugging Face name
settings-server-hf-hint = Such as ggml-org/GLM-OCR-GGUF: llama-server downloads it the first time, and it is used instead of the file
settings-server-command = Command to start llama-server
settings-server-command-note = The app doesn't start llama-server. Run this command in a terminal and keep it open while you use the model.
settings-server-one-model = One llama-server runs one model. To start a search model and a reading model, save them as two llama.cpp servers, each with its own port.
settings-server-program = llama-server program
settings-server-program-hint = Only if llama-server isn't on your PATH: llama-server.exe from a llama.cpp release
settings-server-model-file = Model file (.gguf)
settings-server-projector = Image projector (.gguf)
settings-server-projector-hint = Optional mmproj file, for models that embed images
settings-server-extra-args = Extra arguments
settings-server-extra-args-hint = Added at the end of the command
settings-server-extra-args-help = The command already has what the model's job needs: --embeddings, --pooling mean and room for an item for a search model, -c 8192 for a reading model. An argument you give here takes the place of the app's own.
settings-shortcuts-global = Anywhere in Windows
settings-shortcut-popup = Open the quick popup
settings-shortcut-popup-hint = A small window where you are typing, or at the mouse pointer: search, then paste into the program you are in
settings-shortcut-window = Open the full window
settings-shortcut-window-hint = The window with everything: filters, details and settings
settings-shortcut-ignore = Don't record the next copy
settings-shortcut-ignore-hint = Press before copying something private: the next copy is skipped
settings-shortcut-order = Paste the next item in order
settings-shortcut-order-hint = Select several items and press it to start; each press after that pastes the next one. When no items wait, other programs can use these keys
settings-shortcut-win-v = Open the quick popup with Win+V
settings-shortcut-win-v-hint = In place of Windows' clipboard history
settings-shortcut-win-v-help = Windows' own Win+V stays off while this is on, also when the app is closed. Windows Explorer reads this when it starts, so the change works after it restarts or the next time you sign in. Turning this off, or uninstalling the app, gives Win+V back to Windows.
settings-win-v-waiting = Works after Windows Explorer restarts
settings-win-v-restart = Restart Windows Explorer
settings-win-v-start-at-sign-in = Win+V opens the popup only while the app runs. Turn on “Start when you sign in” in General to have it ready each time.
settings-shortcut-not-usable = Not usable
settings-shortcut-taken = Used by another app
settings-shortcuts-local = Inside the app
settings-shortcut-paste = Paste the selected item into the program you were using
settings-shortcut-paste-hint = This works when the window was opened with the shortcut
settings-shortcut-paste-help = Otherwise, and for programs that run as administrator, the item is only copied.
settings-shortcut-paste-plain = Paste the selected item as plain text, or the text in an image
settings-shortcut-copy-only = Copy the selected item without pasting it
settings-shortcut-pin = Pin or unpin
settings-shortcut-name = Name the selected item
settings-shortcut-new-text = Write a new text and keep it pinned
settings-shortcut-delete = Delete
settings-shortcut-delete-plain = Delete, while the search is empty
settings-shortcut-tag = Add a tag
settings-shortcut-view = Switch between Grid, List and Detail
settings-shortcut-details = Open details
settings-shortcut-used-twice = Used twice
settings-shortcut-built-in-clash = A built-in key
settings-shortcut-move = Move through the list
settings-shortcut-move-grid = Move between cards in the grid
settings-shortcut-popup-kinds = Show one kind in the popup, while the search is empty
settings-shortcut-quick-paste = Paste one of the first nine items
settings-shortcut-undo-delete = Bring back what was just deleted
settings-shortcut-select-one-more = Select one more item, or unselect it
settings-shortcut-select-up-to = Select all up to the one you click
settings-shortcut-select-next = Select the next or previous one too
settings-shortcut-select-all = Select every item shown
keys-click = click
settings-shortcut-menu = Open the menu of the selected item
settings-shortcut-full-screen = Show the selected image full screen
settings-shortcut-keys = Show every key
settings-shortcut-escape = Close details, clear the search, or hide
settings-shortcut-built-in = Built in; can't be changed
# The built-in keys, which can't be changed.
settings-shortcuts-fixed = Keys that stay the same
settings-shortcuts-note = Click a shortcut, then press the new keys. Backspace turns it off, Esc cancels.

## The window that asks for a backup's password, and the backup's file

backup-export-title = Lock the backup with a password
backup-restore-title = Restore the backup
backup-password = Password
backup-password-again = Password again
backup-show-password = Show the password
backup-hide-password = Hide the password
backup-password-short =
    { $count ->
        [one] Use at least 1 character.
       *[other] Use at least { $count } characters.
    }
backup-passwords-differ = The two passwords are not the same.
backup-forget-warning = If you forget this password, nobody can open this backup.
backup-export-next = Save the backup…
backup-restore-start = Restore
backup-checking = Checking the password…
backup-refused = The password is wrong, or the file was changed or damaged.
# The name a new backup's file gets; the date is like 2026-11-17.
backup-file-name = Clipboard history { $date }
backup-file-type = Clipboard Manager backup
backup-all-files = All files

## Errors, statuses, messages and the tray icon

error-saving-item = Could not save the item: { $error }
error-saving-image = Could not save the image: { $error }
error-saving-settings = Could not save the settings: { $error }
error-deleting = Could not delete: { $error }
error-copying = Could not copy: { $error }
error-clipboard-busy = Could not copy: another program is holding the clipboard open. Try again.
error-opening-folder = Could not open the folder: { $error }
error-opening-in-photos = Could not open the image in Photos: { $error }
error-private-browser = Couldn't open a private window in your browser.
error-not-a-file = That path is not a regular file.
error-file-too-large = The file is larger than 256 KB.
error-file-too-large-hash = The file is larger than 64 MB.
error-no-editor = No supported code editor (VS Code or Cursor) was found.
error-no-target-window = Open another program first to type into it.
error-background-crash = A background task stopped because of an error. The log file has the details.
error-tray-unavailable = The system tray icon is not available: { $error }
error-start-at-sign-in = Could not change “Start when you sign in”: { $error }
error-hotkeys-unavailable = Shortcuts that work anywhere in Windows are not available: { $error }
error-hotkey-taken = { $keys } is already used by another app or by Windows. Choose other keys in Settings, Shortcuts and pasting.
error-hotkey-invalid = Cannot use the shortcut { $keys }: { $error }
error-win-v-full = Windows' list of turned-off Win shortcuts is full, so Win+V can't open the popup.
error-win-v-registry = Could not change Windows' Win+V setting: { $error }
error-win-v-restart = Could not restart Windows Explorer. If the taskbar is gone, press Ctrl+Shift+Esc, choose Run new task and enter explorer. Otherwise, sign out and back in for the Win+V change to work.
error-win-v-restart-elevated = The app runs as administrator, so it doesn't restart Windows Explorer. Sign out and back in for the Win+V change to work.
error-win-v-restart-shell = Your taskbar isn't run by Windows Explorer, so the app doesn't restart it. Sign out and back in for the Win+V change to work.
error-indexing-skipped = Indexing failed on an item; it was skipped.
error-indexing = Could not index items for search by meaning: { $error }
error-query-embedding = Could not search by meaning: { $error }
error-model = Could not load the search model: { $error }
error-model-test = The test failed: { $error }
error-models-dev = Could not look the model up on models.dev: { $error }
error-ocr-unavailable = Cannot read text in images: { $error }
error-server-unreachable = Can't reach the server at { $host }. Check that it is running and that its address is right.
error-server-needs-key = The server needs an API key, or the key is wrong. Check the key in the server's settings.
error-server-needs-key-said = The server refused the key or this model: “{ $said }”. Check the key in the server's settings.
error-server-not-found = The server doesn't know this address or model: “{ $said }”
error-server-refused = The server refused the request: “{ $said }”
error-server-failed = The server failed (error { $status }): “{ $said }”
error-server-no-images = The server doesn't take images: “{ $said }”
error-server-no-models = The server offers no models.
error-server-bad-answer = The server's answer is not what the app expected.
error-server-other-program = Another program, “{ $program }”, uses { $host }, not Unsloth Studio. Check that Unsloth Studio is running, and put the address it shows in the server's settings.
error-server-other-program-studio = Another program, “{ $program }”, uses { $host }, not Unsloth Studio. Unsloth Studio runs at { $studio }: put that address in the server's settings.
error-server-unnamed-program = Another program uses { $host }, not Unsloth Studio. Check that Unsloth Studio is running, and put the address it shows in the server's settings.
error-server-unnamed-program-studio = Another program uses { $host }, not Unsloth Studio. Unsloth Studio runs at { $studio }: put that address in the server's settings.
error-server-studio-moved = Nothing answers at { $host }, but Unsloth Studio runs at { $studio }: put that address in the server's settings.
error-settings-unreadable = Could not read the settings ({ $error }). The app now uses the default settings. The old file is saved as { $copy }
error-settings-unreadable-no-copy = Could not read the settings ({ $error }). The app now uses the default settings. The old file could not be copied either: { $reason }
error-history-moved-aside = Your history couldn't be opened, so a new, empty one started. The old one was kept as { $file }
error-start-failed = Clipboard Manager could not start.
status-connecting = Connecting to { $host }…
toast-copied = Copied
toast-copied-admin = Copied. That program runs as administrator, so Windows doesn't let this app paste into it. Press Ctrl+V there.
toast-copied-text = Copied text
toast-paste-failed = Copied. Press Ctrl+V to paste.
toast-saved = Saved
toast-new-text = Saved and pinned
toast-deleted = Deleted
toast-updated = Updated to { $version }
toast-update-rolled-back = The update to version { $version } didn't work, so the previous version is back.
toast-update-rolled-back-detail = The app won't install version { $version } again by itself.
toast-launcher-gone = The app no longer starts llama-server. Start it with this command:
toast-copy-command = Copy the command
toast-pinned-group =
    { $count ->
        [one] Pinned 1 item
       *[other] Pinned { $count } items
    }
toast-unpinned-group =
    { $count ->
        [one] Unpinned 1 item
       *[other] Unpinned { $count } items
    }
toast-deleted-group =
    { $count ->
        [one] Deleted 1 item
       *[other] Deleted { $count } items
    }
toast-copied-group =
    { $count ->
        [one] Copied 1 item
       *[other] Copied { $count } items together
    }
toast-copied-group-pictures =
    { $count ->
        [one] Copied 1 item
       *[other] Copied { $count } items together
    }, without { $pictures ->
        [one] 1 picture
       *[other] { $pictures } pictures
    }
toast-pictures-not-together = Pictures can't be copied together
toast-tag-added-group =
    { $count ->
        [one] Added #{ $tag } to 1 item
       *[other] Added #{ $tag } to { $count } items
    }
toast-deleted-key = Deleted. Next time: { $keys }
toast-deleted-key-alone = Deleted. Next time: the Delete key
toast-copied-key = Copied. Next time: { $keys }
toast-pinned-key = Pinned. Next time: { $keys }
toast-unpinned-key = Unpinned. Next time: { $keys }
toast-imported =
    { $count ->
        [one] Imported 1 file
       *[other] Imported { $count } files
    }
toast-backup-saved =
    { $count ->
        [one] Saved 1 item in the backup
       *[other] Saved { $count } items in the backup
    }
toast-backup-restored =
    { $count ->
        [0] Nothing new to add from the backup
        [one] Added 1 item from the backup
       *[other] Added { $count } items from the backup
    }
toast-backup-skipped =
    { $count ->
        [0] None were in your history already
        [one] 1 item was in your history already, so it was skipped
       *[other] { $count } items were in your history already, so they were skipped
    }
toast-backup-stopped = Backup stopped; no file was saved
toast-backup-restore-stopped =
    { $count ->
        [0] Restore stopped; nothing was added
        [one] Restore stopped after adding 1 item
       *[other] Restore stopped after adding { $count } items
    }
toast-backup-not-saved = Could not save the backup
toast-backup-not-restored = Could not restore the backup
toast-backup-refused = This backup can't be opened: the password is wrong, or the file was changed or damaged.
toast-backup-not-a-backup = This file isn't a Clipboard Manager backup.
toast-backup-newer = A newer version of the app made this backup. Update the app to restore it.
toast-history-moved-aside = Your history couldn't be opened, so a new, empty one started.
toast-history-kept-as = The old one was kept in the data folder as { $file }
toast-restore-backup = Restore from a backup…
toast-pruned-age =
    { $count ->
        [one] Deleted 1 item older than { $age }
       *[other] Deleted { $count } items older than { $age }
    }
toast-pruned-limit =
    { $count ->
        [one] Deleted 1 item over your history limit
       *[other] Deleted { $count } items over your history limit
    }
toast-cleared =
    { $count ->
        [one] Cleared 1 item
       *[other] Cleared { $count } items
    }
toast-rule-deleted = Deleted the rule
toast-tag-removed =
    { $count ->
        [one] Removed #{ $tag } from 1 item
       *[other] Removed #{ $tag } from { $count } items
    }
toast-skipped-private = Not saved: marked private
toast-skipped-by = By { $program }
toast-skipped-from = From { $program }
toast-skipped-password = Not saved: a password
toast-skipped-api-key = Not saved: an API key
toast-skipped-sign-in = Not saved: a sign-in token
toast-skipped-private-key = Not saved: a private key
toast-skipped-link = Not saved: a link with a password
toast-skipped-key = Not saved: a key
toast-hint-characters =
    { $count ->
        [one] 1 character
       *[other] { $count } characters
    }
toast-skipped-rule = Not saved: one of your rules skips it
toast-never-record-question = Never record from { $app }? Copies from it won't be saved.
toast-never-record = Never record
toast-app-ignored = Copies from { $app } won't be recorded. You can remove the rule in Settings, Privacy.
toast-win-v-restart-question = Restart Windows Explorer now so that Win+V opens the popup? The taskbar goes away for a few seconds.
toast-win-v-give-back-question = Restart Windows Explorer now to give Win+V back to Windows? The taskbar goes away for a few seconds.
toast-win-v-restart = Restart Windows Explorer
toast-win-v-restarting = Restarting Windows Explorer…
toast-win-v-ready = Win+V opens the quick popup now
toast-win-v-given-back = Win+V opens Windows' clipboard history again
tray-show = Show Clipboard Manager
tray-pause-recording = Pause recording
tray-resume-recording = Resume recording
tray-quit = Quit
tray-tooltip-paused = Clipboard Manager · Recording paused

## Quick popup, search filters, inline editing, and richer cards
popup-title = Quick paste — Clipboard Manager
popup-pasting-into = Pasting into { $app }
popup-ready-to-paste = Ready to paste
search-mode-words-fuzzy = By words
details-edit = Edit
details-save = Save
details-cancel = Cancel
details-strip-markdown = Strip Markdown
details-trim-whitespace = Trim spaces
details-copy-color = Copy { $value }
details-matches =
    { $count ->
        [one] 1 match
       *[other] { $count } matches
    }
item-edit = Edit text
item-strip-markdown = Strip Markdown
item-trim-whitespace = Trim whitespace
card-code = Code
filter-inline-remove = Remove filter
toast-clip-saved = Clip updated
toast-preset-saved = Preset saved
toast-transform-empty = That transform didn't apply to this item
toast-type-failed = Couldn't type the text into that window.
toast-type-admin = That program runs as administrator, so this app can't type into it.
