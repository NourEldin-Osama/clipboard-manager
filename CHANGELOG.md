# Changelog

What changed in each version, for the people who use the app. Each release
starts its notes with the section of the version it was built from, so add
the notes here before a push that makes a release.

## 0.18.1

- Fixed: Show QR code showed nothing in the full window. It worked only
  in the quick popup.
- On some PCs the quick popup was drawn lower and further right than its
  buttons, beside a black band. This version should fix it.

## 0.18.0

- Ctrl+V in any program can paste your last copy without its Markdown
  marks and without the spaces around it. Turn it on in Settings,
  Clipboard, Advanced: Clean what Ctrl+V pastes too (Windows only). Code
  stays as you copied it.
- Selected items show their number, and Paste together and Copy together
  follow it.
- F1 shows every shortcut on cards by what it is for, with a search and a
  button to change them.
- Close all, or Shift+Esc, closes every message at once. Messages no
  longer cover the popup's buttons, and a delete says what it deleted.
- Each kind of item has its own color in the filters, rows and cards, and
  code has one too. Tags get different colors while there are free ones,
  so a tag may change its color once.
- A copied color shows its value and a button for its other notation in
  one block.
- In the menu beside Paste and Copy, a name says Paste when it pastes and
  Copy when it only copies.
- Titles have the whole line in the lists, pictures on cards are sharp,
  and a click on the picture in the details opens it full screen.
- Settings show the state of each server and a clear way to fix one that
  doesn't answer.
- Arabic: links, code and commands read from the left, as they are
  written, and menus and their symbols are mirrored properly.
- Fixed: a copy could be missed when another program read the clipboard
  at the same moment.
- Fixed: the app could close when it read and wrote the clipboard at the
  same moment.

## 0.17.0

- The menu beside Paste and Copy now offers what fits the item, the
  likely actions first, each with its own colored symbol:
  - Text: sort, number or join its lines, remove empty or repeated
    lines, change its case, remove Arabic diacritics, or hide passwords,
    keys and emails in it.
  - Code and JSON: tidy or minify JSON, turn it into YAML, encode or
    decode Base64, or copy it as a Markdown code block.
  - Links: remove tracking parts, copy only the site, copy as a Markdown
    or HTML link, open in a private window, or show a QR code.
  - Images: copy as a file, JPEG or WebP, half the size, turned, or
    without hidden details such as the place it was taken.
  - Files and copied paths: open the file, show it in Explorer, open it
    in Terminal or a code editor, or copy its path in another form.
- Search in the menu, move with the arrow keys and press Enter. A strip
  at the bottom shows the result before you copy it.
- Combine, beside the menu's search, puts several actions together into
  one result. Save the ones you use often under a name.
- The one or two likeliest actions also show as buttons under the text.
- Ctrl+Shift+R repeats the last action on the selected item.
- Type as keystrokes writes the text into programs that don't let you
  paste.
- Find and replace while editing a text.
- Fixed: after a change of theme, or after long use, some small texts
  showed pieces of other letters.

## 0.16.1

- Keep the "+N tags" button on the same row as the tag pills by fitting as
  many tags as fit on one line, and size its dropdown to the tags it holds
  (up to four rows before scrolling).
- Keep the quick popup's Copy/Paste action bar steady at the bottom of the
  preview pane; Trim spaces and Strip Markdown now sit above the divider.
- Show up-to-date program icons in the Programs filter menu, button and
  older copies when Store/MSIX apps such as Microsoft Teams or Snipping
  Tool update their install folder.

## 0.16.0

- Name any item with F2 or with Add a name in its details, and find it by
  that name. A named item stays, like a pinned one.
- Paste several items one by one: select them, press Alt+B, then each
  Alt+B pastes the next one. A small window shows what comes next, and
  the shortcut can be changed in Settings, Shortcuts and pasting.
- Write a new text in the app with Ctrl+N, for words you use often. It
  is saved pinned.
- The popup has a row of icons to show only text, links, images, files or
  pinned items. The left and right arrows go through them.
- The popup opens where you are typing in more programs: browsers and
  programs built on them, Word and Visual Studio. It opens above the line
  when there is no room below it, and gets shorter when neither side has
  room for all of it.
- Shift+Enter on an image with text in it pastes that text.
- The menu beside Paste gives a text in capital letters, in small
  letters, on one line or as tidy JSON.
- Get started has two new steps, each one click: start when you sign in
  to Windows, and make Win+V open the app, not Windows' own history. In
  a narrow window the steps have the whole window.
- With nothing selected, the details pane shows three keys instead of
  eleven. F1 shows them all.
- A picture in the details stands in the middle of the pane.
- A date of this year leaves the year out.
- In the Grid view, a short text is larger when its card has room, and a
  link's card says its site once.
- Fixed: editing a text in the full window closed by itself, also when
  the popup opened, and Esc while editing in the popup closed the whole
  popup.
- Fixed: the message after an update covered Paste in the popup. It now
  shows in the full window only.
- Fixed: the cursor stood on the first letter of the search hint.
- Fixed: in Arabic, some lines that wrap had their words in the wrong
  order, and what came after some words touched their last letter.

## 0.15.0

- The quick popup starts on what you copied last, below the pinned items,
  so Enter pastes it at once.
- The popup shows eight whole rows instead of six, with longer titles.
  Each row still names the program and the tags.
- The popup's preview has one clear button, Paste or Copy, with its key.
  Edit, Pin and Delete are icons beside it.
- The number of results shows inside the popup's search field, so the
  list no longer moves while you type.
- The Grid view has no holes: each row of cards is as tall as its tallest
  card, and more cards show at once. With a long history, opening it
  takes much less work from the processor.
- JSON shows as code, in its colors, and a text that starts with only a
  bracket gets a title that says what is in it.
- The buttons on a hovered row start with Copy. Delete is now the last
  one, apart from the others: mind that Copy was there before.
- When search by meaning is off, the search field and Settings both say
  By words. A small typo is still fine.
- Details and rows cut less: each fact stays whole on its line, and a tag
  is no longer cut at the end of a row.
- In Arabic, a code card names the language and its lines in the right
  order.
- The day headings change at midnight without a new copy.

## 0.14.1

- Fixes a crash in 0.14.0: the app closed as soon as a message that
  stays on screen showed, such as the one that offers an update. If 0.14.0
  closes before you can update, turn off Animation effects in Windows
  (Settings, Accessibility, Visual effects), open the app and update. You
  can turn them on again afterwards.
- Copying in another program no longer fails now and then while the app
  runs. The last build of 0.14.0 caused this.

## 0.14.0

- Settings, Servers: each model program on this PC has a switch. Turn
  one off and the app stops looking for its server, so a program you do
  not use is no longer checked every 2 seconds. A saved server stays as
  it is.
- A hovered row keeps its text as it is: the text ends in a short fade
  before the buttons. Before, it was cut shorter under the pointer.
- Rows, cards, messages and switches start quick and settle into place.
  A message under the pointer shows whole, also when its fade had begun.
- The keys named on the Copy button are easier to read.
- The Programs menu keeps its height while you search it.
- Chips, menu rows and the tinted buttons show when they are pressed,
  and screen readers name them.
- When another program holds the clipboard, the message says so in the
  app's language. Before, part of it was in English.
- A row and Details count several copied files the same way: "3 files".
- Small headings, such as Today in the list and Sort by in its menu, are
  no longer in capital letters.

## 0.13.0

- New installs no longer start at sign-in, and keep a tray icon. Saved
  settings keep their own choices.
- Clicking a suggested tag in Details adds it. Before, the click closed
  the tag field and added the half-typed text instead.
- With several items selected, a Paste button comes first when there is
  a program to paste into.
- When the app can't press Ctrl+V in the other program, a message says
  "Copied. Press Ctrl+V to paste." Before, nothing said so.
- The filters wrap onto a second row in a narrow window, and Sort by
  stays in view. In a very narrow or zoomed-in window the search field
  moves under the buttons instead of running under them, and the tags
  start their own row instead of leaving their dividing line alone.
- In the quick popup, the selected row no longer sits half under the
  fade at the bottom of the list, and a row of several copied files
  says how many files it holds.
- The keys sheet (F1) and Settings, Shortcuts list the keys that select
  several items, select every item and bring back what was just deleted.
- A shortcut set to a built-in key, or two shortcuts on the same keys,
  are marked. In the shortcut field only Backspace turns a shortcut off.
- The search mode menu says when search by meaning is off, with a link
  to set it up.
- Saving a backup: Enter in the first password field goes to the second,
  and cancelling the file window keeps the typed password.
- Deleting a server that holds a model in use says what turns off; text
  in images is then read by Windows again.
- With the arrow keys you can now leave a button or filter that has the
  keyboard, and Shift with the arrows selects several cards in the grid.
- The "+N tags" menu has a search when it is long; the getting-started
  checklist closes once the steps that aren't optional are done; long
  file names in Details are cut so their folder still shows; the quick
  popup shows the copy key when there is no program to paste into.
- Smaller fixes: a bigger close button on messages, no "skipped" line
  after a restore that skipped nothing, clearer texts, and better names
  for screen readers.
- The keys sheet (F1) looks like the other sheets: what each key does
  stands on the line of its key caps, and the keys start at one edge.
  Its list keeps a clear gap before the scroll bar, also in Arabic.
- The note at the corner of the screen has a close button; a right-click
  on it closes it too.
- Menus, pills, margins and gaps are evened out across the window, the
  popup and Settings, also in Arabic. A tag's remove button in Details is
  easier to hit.
- The app no longer starts llama-server. A llama.cpp server's settings
  show the command that starts it, with a Copy button. If the app
  started llama-server for you before, a message gives you the command
  once; the search index of that model is built once more.
- Settings, Servers shows each model program on this PC: running, with
  its models to use; installed, with the command that starts it while
  the app waits for it; or where to download it. The app only looks for
  the program's files in their usual places and on PATH. AI & Search
  shows them too while search or reading has no model yet.
- Reading models are all treated the same: the Model type menu is gone,
  every model gets one prompt that you can change, and every answer
  loses the model's thinking, special tokens and lines it repeated over
  and over. Prompts you saved stay as they are.
- Use on a model found on this PC now works for reading models too,
  turns the job on and tests the model. Add keeps the reading models.
- A model menu shows as soon as a saved server lists models, and Show
  all models lists the ones whose names don't say what they do. The
  server editor has Save and use.
- Naming a well-known search model fills in its prompts. Prompts, vector
  size and Send images sit under Advanced.
- Search by meaning and reading text in images say why they don't work,
  with the error and Try again. The question before sending to a server
  outside this PC shows in the section it is about.
- Clear history can be undone, as a delete can. So can adding files,
  restoring a backup, removing a tag from every item and deleting a
  privacy rule: their messages have Undo.
- In the grid, the arrow keys move between cards while you search: Right
  at the end of the search text goes to the next card, and then both
  arrows move between cards.
- Delete on its own deletes the selected item while the search is empty.
- A message of more than two words stays 4 seconds. A "Not saved"
  message forgets the copy's text after a minute that no window shows
  it. With "hide the window after copying" on, no old "Copied" message
  waits for the next open.
- A picture shown full screen can be pasted, copied and deleted with the
  usual keys, and a count such as "3 of 12" shows at the top.
- The quick button on a row or card pastes when there is a program to
  paste into.
- The privacy rules name their fields; Change beside the key that skips
  the next copy opens its shortcut, ready for the new keys; an empty
  list with a tag chosen offers to search all items.
- A running backup or restore can be stopped. A stopped backup leaves no
  file; a stopped restore keeps what it added, with Undo.

## 0.12.5

- Newer versions of the libraries the app is built on: egui for the
  window, Windows' own libraries and the one that reads folders for
  import. Among egui's fixes: smoother touchpad scrolling on Windows.

## 0.12.4

- When another program uses Unsloth Studio's port, Studio moves to the
  next free port, and search by meaning stopped with only "404 page not
  found". The app now says which program uses the address and where
  Unsloth Studio runs, with a button that saves Studio's address in one
  click. It also finds Studio on its new port by itself.

## 0.12.3

- Restarting Windows Explorer for Win+V no longer leaves the screen
  black when Explorer closes its taskbar but doesn't start again: the
  app now starts it again itself.

## 0.12.2

- The quick popup starts fresh each time it opens: no search, every
  kind, every program and no tag, with the newest copies first, or the
  best matches first while you search. The full window keeps its own
  search, filters and selected item, and they come back when the popup
  closes. Opening the full window from the popup goes on with the
  popup's search and selected item.
- On Windows, Win+V can open the quick popup in place of Windows'
  clipboard history: turn it on in Settings, Shortcuts and pasting.
  Windows Explorer has to restart once for it to work, and the app
  offers to do that. Turning it off, or uninstalling the app, gives
  Win+V back to Windows.
- Connections to servers over HTTPS use post-quantum key exchange when
  the server supports it.
- The libraries the app is built with are updated, with fixes for known
  security problems.

## 0.12.1

- The window no longer stays black when something other than the app
  shows it again, such as Windows or another program, or when the popup
  opens after the window was hidden with a picture full screen.

## 0.12.0

- Settings, Privacy, Backup saves your whole history in one file locked
  with a password: every item with its tags, pins and pictures. Import a
  backup adds its items to your history and skips the ones already
  there. Settings and API keys stay out of the backup, and nobody can
  open a backup whose password is forgotten.
- When your history can't be opened and a new, empty one starts, the
  message stays until you close it and offers to restore from a backup.
- When a new version doesn't start, the app goes back to the previous
  one by itself. The previous version stays on your PC until the new one
  has stayed open for 10 seconds; after two starts that never got there,
  the next start brings the previous version back. It says so in a
  message, and it won't install the failed version again by itself.
- Smart search marks a result that has none of your words, but is
  similar in meaning to your search, with a By meaning label.
- Search finds Arabic words however their letters were typed: with or
  without a hamza, with or without diacritics or the tatweel, and with
  the other common ways to write the same letter. A word that matches is
  highlighted whole, so its letters stay joined.
- Typing Arabic in the search box, a tag or a setting puts the cursor
  where the next letter goes. Home, End and Backspace work on Arabic
  text, the Left arrow moves the cursor to the left in an Arabic line,
  and a click puts it where you click.
- On Windows, the data that search by meaning uses is now encrypted
  with your history's key, like your items and pictures. The first start
  encrypts it in a moment, and the history's file gets smaller.
- Settings, Clipboard, Recording has a new switch under Merge duplicate
  copies, off at first: it also merges copies that differ only in spaces
  or blank lines before or after the text.
- Under Remove Markdown marks, Marks to remove lets you keep some kinds
  of marks, such as headings or links, when the app copies or pastes.
- A switch that is off has a lighter outline.
- In Settings, Privacy, Where your data goes, each answer sits close to
  its name.
- The search field leaves its buttons the room they need, so they no
  longer cover the end of your search in any language.

## 0.11.0

- Search can show only the copies from the programs you pick: a Programs
  menu after the kind filters lists the programs your copies came from,
  each with its own icon and how many copies it gave, the most first.
  Its search finds a program by its name or its file name, and you can
  pick several. While you search, each program counts its results, and
  one with none is dimmed. When the programs you picked hide every
  result, a link shows the copies from every program again.
- The number on each filter is what choosing it would show: with a
  program or a tag picked, the kinds, tags and programs count only what
  goes with it. A filter with nothing to show is dimmed.
- Code shows in colors in the details pane and on the grid's cards:
  keywords, functions, text in quotes, numbers, types and comments, the
  same in both themes. The app tells about 20 languages apart from the
  code itself and leaves code plain when it isn't sure. Settings,
  Appearance, Code in colour turns the colors off, and Settings, About
  lists the licenses of the languages that color the code.
- Settings, Privacy, Add a rule lists every program in your history
  instead of the last eight, with a search, and a program without an
  icon of its own shows the generic one.
- The model menus and the Add a rule menu stay where they are while you
  type in their search.
- The libraries the app is built with are up to date, among them the
  history's database and the one for web requests.

## 0.10.0

- Scrolling with a laptop's touchpad is smooth, as in a web browser: the
  list follows the fingers, coasts on after a quick swipe, and no longer
  jumps after a long scroll through a big history.
- Switching between List and Grid keeps the item you were looking at in
  its place.
- A double-click on the edge between the details pane and the list gives
  the pane its first width again.
- The search-mode menu fits its text in every language, and the spinner
  that shows while items are indexed turns smoothly.
- Settings, Clipboard, Advanced has two switches, both off at first, for
  when the app copies or pastes an item. Trim spaces around text leaves
  out the spaces and blank lines before and after its text, and Remove
  Markdown marks makes headings, bold, links and other marks plain text.
  The history keeps every item as you copied it.
- OpenRouter has a switch, Only providers that keep no data, on at
  first. Free models need it off: only providers that may keep what they
  get serve them.
- When a server refuses a key or a model, the message says why in the
  server's own words. A long error wraps in its row, and a button copies
  it.
- The model menus on AI & Search and in a server's settings have a
  search field that finds a model by its name, its id or its server's
  name. Models show the name their server gives them, such as
  OpenRouter's, with their id under it. A model added from the list
  takes that name, and Fill in details uses it when models.dev doesn't
  list the model.

## 0.9.1

- On Windows, the app turns start at sign-in on and off itself. It
  works as before, and an entry turned off in Task Manager's Startup
  apps stays off.
- The libraries the app is built with are up to date, among them the
  ones for global shortcuts, file dialogs and the history's database.

## 0.9.0

- A picture can fill the screen: the button beside Save in the details
  pane, View full screen in its menu, or F11. The arrow keys and the
  arrows on screen go to the previous and next picture, the mouse wheel
  zooms, dragging moves a zoomed picture, and Esc puts the window back.
  A small picture keeps its own size.
- On Windows, Open in Photos shows a picture in the Photos app, and its
  button has the Photos app's own icon. Photos gets a copy among the
  temporary files, which the app deletes later.
- Every delete has its own message with Undo, and Ctrl+Z undoes one
  delete after another. A deleted item can come back for 20 seconds,
  also after its message has closed. Older messages stack behind the
  newest, fainter, and every message has a close button.
- A window shown by a shortcut or a second start is shown again when it
  has drawn nothing, so it doesn't stay black.
- In Settings, the choices stay still under the pointer, and the chosen
  one fills its part. The note that changes are saved ends where the
  cards end, the first title lines up with the page list, and a note
  under a changed setting has even room around it.
- Dark panels shows only in the dark theme, and the answers in Where
  your data goes start on one line, closer to their names.
- What's new has even margins, a bigger close button and a Close button
  at the end.
- The lit Grid, List or Details pane button fills its part of the
  switch.

## 0.8.0

- Pause moved from the top bar to the far end of the status bar. While
  recording is paused, it says Resume and the status bar turns amber.
- The top bar has a Grid and List switch, and a Details pane button
  that opens or closes the pane beside either one. Ctrl+L still steps
  through Grid, List and Detail. The Add button says Add files.
- Settings has a new look. Each page has a title and one card for each
  section, with a row per setting. Notes have an icon, warnings are
  amber, and a changed setting's reset button sits beside it.
- Search by meaning can use a model server running on this PC in one
  click: the app finds llama.cpp, Ollama, LM Studio, vLLM and Unsloth
  itself, and offers them in AI & Search and the Get started checklist.
- Grid cards can fit their content: Settings, Appearance, Card height.
  All the same stays the default. Cards that fit their content stack in
  columns, and the up and down keys move within a column.
- A selected card is tinted as well as outlined. A copied color shows a
  small swatch beside its value instead of filling the card. Code on
  cards is a little larger, and an SQL statement shows as code.
- A copy whose program can't be read, such as one made before 0.6, now
  shows a proper name: Microsoft Word, not WINWORD.EXE, or Outlook, not
  OUTLOOK.EXE. A program without an icon shows a plain program icon.
- List rows name the program on their second line, with its small icon,
  then one fact for some kinds (a picture's size, a color's other
  notation, a file's folder) and the tags.
- Cards, like rows, show an item from the past week by its day, now
  written in full, such as Monday.
- The details pane sits beside the grid or the list, about two fifths
  of the window wide at first, so Detail view gives the list most of
  the room. A short text shows larger there.
- The details pane starts with its buttons in one row that stays while
  you scroll: Paste or Copy, Pin, the item's own actions and Delete.
  Under the content, one line says when and where it was copied.
- The status bar shows the main keys: paste, when there is a program to
  paste into, copy, and F1 for all shortcuts. It no longer counts your
  items; the filters do.
- The status bar says "Search by meaning is on", with the model's name
  in its tip. With no search model yet, it says so in gray, not red.
- A faint scroll handle stays in sight, and a thin line above the status
  bar shows that the list goes on. Menus have a firmer shadow, and the
  cards and rows under an open menu no longer light up.
- While searching, the selection follows the best match as results come
  in, until you pick another item. Found words are marked in amber, and
  only strong matches show relevance bars.
- Weaker matches wait behind one quiet link under the strong ones: Show
  N weaker matches, then Hide N weaker matches. The down arrow from the
  last strong match opens it too.
- While the weaker matches are hidden, the filters and tags count only
  the matches on screen, so their numbers add up.
- The quick popup shows each item on one line, without day headers, so
  all nine numbered items fit. Its hints fit one line: paste, quick
  paste and all shortcuts.
- In the quick popup, the selected row shows a long title on two lines,
  a thin line sets the pinned items apart, and a fade shows that the
  list goes on.
- The right-click menu shows an icon for each action and always starts
  with Paste. When there is no program to paste into, Paste is grayed
  out, with a hint that says how to open the window over one.
- Never record from this program, in the right-click menu, asks first,
  with Never record and Cancel. The message after it offers Undo.
- Ctrl+C is the new default key to copy the selected item; with text
  selected in the search field, it copies that text. An update keeps
  your key (Ctrl+Enter); Settings, Shortcuts and pasting can change it.
- Alt+Enter opens the selected item's details. Shortcuts are drawn as
  the same key caps in every place.
- The settings column starts beside the page list and uses more of a
  wide window. The short line under each setting says more, so about
  half of the info buttons are gone.
- Settings has eight pages. Search & AI is now AI & Search, and the new
  Servers page lists your saved servers and those found on this PC,
  with Add. A server's editor says Back to Servers.
- AI & Search starts with the Use search by meaning switch. A chip
  beside it says Ready, Off, Loading, Not set up or Not working, with a
  gray line under the name that says what this means.
- Meaning matches to show is now How close the meaning must be, with
  Anything related, Close and Very close. The model in use sits under
  Advanced, and Read text in images says Read by instead of Engine.
- The model menus list every model your saved servers have, not only
  the ones added in a server's editor. Picking one adds it to its
  server and uses it.
- Add a rule, in Settings, Privacy, offers the programs in your history.
  General says the app starts hidden in the tray only when it will.
- In Arabic, counts from 11 to 99, and two, take their right forms, also
  in the pinned count. Arabic text is drawn a tenth larger, so it looks
  as large as the Latin text beside it.
- In Arabic, text, links, paths and tags written left to right line up
  on the left, as in English.
- In Arabic, program names, addresses and file paths keep their order
  inside sentences, and shortcuts such as Ctrl+1 to 9, color values and
  the facts in the details pane read in order.
- In the dark theme, pictures in cards and rows rest at about 80% of
  their brightness, and show in full under the pointer, when selected
  and in the details pane.
- In the dark theme, cards have a clear edge, as clear with Darker
  panels as with Lighter, and gray text, tags and pins are easier to
  read.

## 0.7.2

- Updates show in one message at the bottom right of the window (bottom
  left in Arabic) instead of a bar under the search box. It shows the
  download with its progress and Cancel, then Restart to update, or the
  reason it failed with Try again. Its close button hides it until the
  next step.
- Settings, About shows the same step of the update with the same
  buttons: Download, Cancel with the progress, Restart to update or Try
  again.
- A newer version found while an update waits to be installed now takes
  its place, so one restart brings the newest version.
- A long word, such as a file path in an error, breaks onto the next line
  instead of running past the edge of a message.

## 0.7.1

- A "Not saved" message, in the window or as a note on the screen, no
  longer squeezes its text into short lines beside its buttons: the
  buttons go under the text.
- After Save anyway, the warning that your history is 90% full shows in
  front of "Saved" instead of behind it.

## 0.7.0

- Messages look new: cards at the bottom right of the window (bottom
  left in Arabic), the newest in front and older ones peeking out above
  it. Point at them to see them all; their time stops meanwhile, and
  while the window is hidden. A later message no longer takes Undo away,
  and Ctrl+Z undoes a delete while its message shows.
- "Not saved" says what the copy looked like (a password, an API key, a
  sign-in token, a private key, a link with a password or a key) and the
  program it came from, with a hint that doesn't give it away. Hold Show
  to see the whole copy.
- When the window isn't in front, such a message shows as the app's own
  note at the corner of the screen. It never takes the keyboard, stays
  quiet during full-screen programs and presentations, and opens the
  window when clicked. Settings, Privacy can turn notes off.
- Alt+C shows a short note, and a badge on the tray icon until the copy
  it skips. While recording is paused, the tray icon is gray and its
  tooltip says so.
- Delete by age and a lower history limit say how many items they
  removed, with Undo.
- When your history is 90% full, a message says so, with a button to
  change the limit.
- New in Settings, Appearance: Dark panels. Lighter, the new default,
  makes the details pane, cards and menus lighter than the window in the
  dark theme. Darker brings back the look of 0.6.
- While searching, the filters and tags count the search results, and
  those with none are dimmed. The quick popup says how many results
  there are.
- Image rows show the read text, the file name or "Image" over the size,
  without repeating it.
- Corners, gaps and colors follow one set of sizes, so the window looks
  more even.
- Filled buttons react to the pointer, rows and cards glide into place
  after a delete or Undo, and messages slide in. With Windows' Animation
  effects off, nothing moves.
- The buttons on a row or card under the pointer name their keys.
- A server's editor keeps your changes when you leave it: the server
  shows "Not saved" until you save or discard them.
- Settings, About copies the details a bug report needs. The log starts
  with the build and Windows' version, and leaves your user name out of
  paths.

## 0.6.1

- If watching the clipboard crashes on a copy, that copy is skipped and
  recording goes on. If it crashes again and again, the status bar says
  "Recording stopped" and offers to start it again. Thumbnails and
  program icons also go on after a file that crashes them.
- The right-click menu shows lines between its groups, and the quick
  popup has an edge, so it stands apart from the window behind it.
- In search results, other sort orders and the Pinned group, an item
  from yesterday says "Yesterday" instead of only its time.
- When the search server stops, the status bar turns red and says so,
  with Try again. The app also asks the server again by itself and
  indexes what waited once it answers. A search model whose server
  wasn't running when the app started now loads once the server is up.
- A picture whose text couldn't be read says so in the details pane,
  with Try again, instead of "reading text…" forever.
- The log leaves out the user name and password a server address can
  carry, and starts a new file after 10 MB.

## 0.6.0

- New type: Noto Sans for Latin, Greek and Cyrillic next to Noto Sans
  Arabic, both in Regular and SemiBold, so the two scripts look alike.
  Titles stand out in SemiBold, and the window uses five text sizes
  instead of thirteen.
- Long text in the details pane keeps its lines to about 70 characters,
  with more room between them.
- The search field, filters, cards, rows and status bar line up on one
  left and one right edge. In a wide window, List view keeps its rows at
  most 900 points wide, in the middle, so the time stays near the text.
- The view button became three: Grid, List and Detail side by side, the
  current one highlighted. Ctrl+L still steps through them.
- Pause shows its word, and reads Resume, in amber, while recording is
  paused.
- While you scroll List or Detail view, the header of the day at the top
  stays in view.
- The status bar names a llama-server model by its file name, not its
  whole path.
- Settings has seven pages, each about one thing: General, Appearance,
  Clipboard (what is kept, and for how long), Privacy (what is never
  kept, and where your data goes), Search & AI, Shortcuts and pasting,
  and About (updates, the data folder, resetting). Each page keeps its
  own scroll position.
- A short gray line under each setting says what it does. The info
  button beside it opens the rest on a click, or with Enter or Space, and
  screen readers read it.
- Privacy shows where each kind of data goes: your history, search by
  meaning, text in images and the update check.
- **Reset all settings** keeps your saved servers and your rules per app.
- Each copy shows the program it came from, with that program's own icon
  and name, such as "Microsoft Edge". A copy from a program built on
  WebView2 names the program you saw, not the WebView2 helper.
- Web addresses show their letters as you read them, such as
  `ar.wikipedia.org/wiki/الرياض`, and search finds them by those letters.
- A color such as `#5865F2` or `rgb(88, 101, 242)` shows a swatch of
  itself and the other usual way to write it. A path to a file or folder
  shows its name first, its folder under it, and Show in folder. Code
  shows a code icon.
- Grid cards are calmer: no kind badge, a quiet footer with the program
  and the time, short text larger, and every picture centered in the
  same frame. Hover the footer for the buttons.
- Sorted by best match, matches that contain all your words, or whose
  meaning is close to the best match's, come first; the rest fold into
  one line, "Show 65 weaker matches". Down on the last result opens them
  too.
- The relevance bars measure the same way: from the typical match up to
  the best one. Before, they showed each score as a share of the best,
  so with models that give unrelated text nearly the best score, almost
  every item had full bars. Grid cards show the bars too.
- The list no longer opens scrolled down by one row, with the first item
  hidden under its header, at start or the first time the window opens
  after starting hidden.
- The details pane's main button says what it does and where: "Paste
  into Microsoft Edge", with its key. Its arrow holds the other ways,
  "Paste as plain text" and "Copy only". When the window wasn't opened
  over another program, it reads "Copy".
- Ctrl+1 to Ctrl+9 paste one of the first nine items at once, in the
  popup and in the full window. The popup numbers its first nine rows,
  shows the keys in a quiet line at the bottom (your own keys, if you
  changed them), and its search hint is short: "Search…".
- A right-click on a row or a card, in the popup too, opens a menu with
  every action and its key, what suits the item (Open in browser, Show
  in folder, Save image as…, Copy the text in the image), "Don't record
  copies from" its program, and Delete last, in red. Shift+F10 opens it
  for the selected item. "Don't record copies from" moved there from the
  details pane.
- On a row, the Delete button keeps apart from Pin and Copy, as on cards.
- F1 opens a sheet with every key, over the full window or the popup;
  F1 or Esc closes it.
- The first time in a run that you pin, copy or delete with the mouse,
  the message names the key that does the same: "Pinned. Next time:
  Ctrl+P".
- Esc closes an open menu, such as Sort by, without also clearing the
  search or hiding the window.
- On a row with one line of text, long text no longer runs under the pin.
- After quitting while the window was minimized, the next start opened it
  tiny, in a corner of the screen. It now keeps its place and size, and a
  window saved that way by an older version opens at its first size.
- Smart search ranks meaning the same way as the relevance bars: from the
  typical match up to the best one. With models that give unrelated text
  nearly the best score, an item that only shares a word no longer comes
  before a close meaning match.
- After an update, the first window that shows says "Updated to 0.6.0",
  with What's new: these notes, built into the app, so they show without
  the internet, even when the update installed as the app quit.
- A new install shows a short checklist to get started: copy something,
  paste with the popup's key, pin an item, and, if you like, turn on
  search by meaning. Each step ticks itself when you do it. The checklist
  shows in the empty list, then above the list, until every step is done
  or you close it.
- Select several items at once: Ctrl+click adds or removes one, Shift+click
  selects a range, Shift+Up and Shift+Down extend it, and Ctrl+A selects
  everything shown. The status bar then shows "3 selected" with Pin, Add a
  tag, Copy together and Delete, and the keys and the right-click menu act
  on them all. One Undo brings back a whole deleted group. Copy together
  puts texts, links and file paths one after another, in list order;
  pictures are left out. Esc goes back to one item. The popup keeps one
  item at a time.
- "Start llama-server for me" also starts reading models, such as
  GLM-OCR: from a file on this PC, or by its Hugging Face name, such as
  ggml-org/GLM-OCR-GGUF, which llama-server downloads the first time.
  While it starts, images wait to be read, search keeps working, and the
  status bar says what is happening. A search model and a reading model
  each need a llama.cpp server of their own, with its own port; the
  server's settings say so.
- Settings from 0.4 or earlier are no longer updated. If you skipped 0.5,
  search by meaning starts off and Windows reads the text in images: add
  your servers again in Settings, Search & AI. The files of the old
  built-in models stay in the `models` folder of the data folder, up to
  1.5 GB; you can delete that folder.

## 0.5.1

- A search server that takes only text no longer fails on every image at
  each start. After its first refusal, images go to it as the text read in
  them, so search by meaning finds them, and one message offers to turn off
  **Send images** for that model.
- **Test** also sends a small test image when **Send images** is on, and
  says whether the server takes images.
- **Send images** works with llama.cpp and OpenRouter: images now go to
  them in their own request format, and a server that refuses one format
  gets the other. For example, EmbeddingGemma 2 on llama.cpp with its
  `mmproj` file finds images by what they show.
- When the search server stops while the app runs, one message says that
  items can't be indexed. Before, nothing showed, and the log got a line
  for each item.
- Server errors are worded in your language: the server can't be reached,
  needs an API key, doesn't know the address or model, refused the request
  (with its own words), failed, or answered something unexpected.
- OpenRouter: every request asks only for providers that don't collect your
  data, and says whether it is a search or an item, as its embedding models
  expect. OpenRouter search models build their index once more.
- In Settings, Esc while typing in a field leaves the field; the next Esc
  goes back, from a server's editor to its page, then out of Settings.
  Before, one Esc left Settings and dropped a server's unsaved changes.

## 0.5.0

- Meaning search and reading text now run on your own servers. Save each
  server once in **Settings, Search & AI**: its type (llama.cpp, Ollama,
  LM Studio, vLLM, Unsloth, OpenRouter or another one, each with its logo),
  a name, its address on any port and its API key, and the models you use
  on it, each with its own name and settings. Picking another model applies
  at once, and each model keeps its own index, so going back to one needs
  no new indexing.
- **Test** checks the connection and each model: a search model shows how
  big its vectors are, a reading model what it read from a test image.
  **Fill in details** looks the model up on models.dev and fills in its
  name, and the prompts that well-known models need. You can also type a
  model the server doesn't list.
- The built-in search model and text reader are gone. If you used the
  built-in search, it is off now: add your server to turn it on again. If
  you used the built-in text reader, Windows reads the text in images now.
  The files they downloaded (up to 1.5 GB) are deleted.
- Reading text in images moved from the Clipboard page to Search & AI, and
  GLM-OCR joins its model types.
- Your servers and models come over by themselves, and your items are not
  indexed again.

## 0.4.3

- The text reader on a server has a **Model type** menu with DeepSeek-OCR-2,
  Unlimited-OCR-2 and MiniCPM-OCR. Picking one fills in the model's name and
  prompt from its guide and sends the settings the guide asks for. Its text
  is saved as plain text: table cells separated by spaces, rows by lines,
  formulas as written. The README tells how to start each model with
  llama.cpp, vLLM or SGLang. A server set up before keeps working as
  "Another model".
- Each answer from a text reader server stops at 4096 tokens (about 3000
  words), so a model that keeps repeating itself can't run for minutes.

## 0.4.2

- Fix: updating the app failed at the end of the download, with "the
  response body is larger than request limit". Copies of 0.4.0 and 0.4.1
  still have this fault, so they can't update themselves to this version:
  download the installer below and run it once. Your history and settings
  stay.
- Downloads continue where they stopped. The update and the built-in search
  models keep what arrived, and after a dropped connection they try again by
  themselves: after 10 seconds, then 30 seconds, 1, 2 and 5 minutes. The
  text reader model continues the next time the app starts.
- Fix: the built-in text reader's model couldn't be downloaded any more,
  because its old address stopped serving it. It now downloads in its newer
  format (12 MB, one time); a model downloaded before keeps working.

## 0.4.1

- The app has its own icon: a copy stack with a magnifier. It shows in the
  taskbar, the Start menu, the desktop shortcut, the tray and the installer.
- Fix: the pause button overlapped the end of the search field.

## 0.4.0

- Fix: a global shortcut changed in Settings worked only after a restart.
- Fix: a few Arabic texts showed their words in the wrong order: a hint
  in the server settings, the vector sizes and two download progress
  texts.
- Lighter while indexing: the window drew about 60 frames a second the
  whole time; now about 8. The status bar shows the run's progress with a
  bar, as "done of total".
- Thumbnails on screen no longer flicker and load again when there are
  many images.
- Screen readers: list rows and cards, the Settings pages, switches,
  text fields and menus have names, and Arabic is read in reading order.
  The control with the keyboard focus gets an outline after Tab; list rows
  and cards leave the Tab order, since the arrow keys move through them.
- Gray text (help texts, times, hints) is easier to read: it now meets the
  usual minimum contrast in both themes, and normal text is a little
  brighter in the dark theme.
- Colored text meets the same minimum: links, the selected page and
  options, status texts, kinds and tags are a deeper shade in the light
  theme and a lighter one in the dark theme, and buttons with white text
  have a deeper fill. Words found by a search show in the strong text
  color on their highlight.
- An installer: clipboard-manager-windows-x64-setup.exe installs the app
  for your Windows account, without administrator rights, with Start menu
  and desktop shortcuts and an entry in Installed apps. Uninstalling asks
  whether to delete your history and settings too. The exe that runs
  without installing stays, and both update themselves.
- Choose what reads the text in images, in Settings, Clipboard: Windows'
  own reader, the built-in one, or a vision model on a server (such as
  DeepSeek-OCR or PaddleOCR-VL) with your own prompt. Windows' reader also
  reads Arabic when it is installed in Windows. New installs use it;
  existing ones keep the built-in reader until you change it. A server
  outside this PC gets a warning, and the app asks before it sends images
  there.
- Quick popup: Alt+V now opens a small window at the mouse pointer with
  the search field and the list. Pick an item and press Enter to paste it
  where you were. The popup closes when you paste, press Esc or click
  elsewhere. A bar at its top opens Settings or the full window, moves
  the popup when you drag it, and closes it; a moved popup still opens
  at the mouse pointer the next time. Alt+Shift+V opens the full window
  too. If you had changed Alt+V, your shortcut now opens the popup.
- Paste into the program you were using: open the window with the shortcut,
  pick an item and press Enter or double-click it. The window hides and the
  item is pasted where you were. Before, Enter and double-click only copied.
  Shift+Enter pastes text without its formatting, and Ctrl+Enter only
  copies. Programs that run as administrator get only the copy, because
  Windows doesn't let the app press keys there. The keys can be changed in
  Settings, Shortcuts.
- Formatting is kept: text copied with formatting (HTML or RTF, from a
  browser or Word, say) pastes back with it. The formatting is stored
  encrypted, apart from the list, and kept up to 2 MB per copy.
- Rules per app: Settings, Clipboard can skip every copy from a program, or
  text that matches a pattern, from one program or any. A pattern is simple
  (with * and ?) or a regular expression. A skipped copy can still be kept
  with "Save anyway". The details show which program a copy came from, with
  a link to stop recording that program.
- Delete by age: Settings, Clipboard can delete items older than a day, a
  week, a month, 3 months or a year. It is off unless you choose a time,
  and it never deletes pinned or tagged items, or files you added.

## 0.3.0

**Your history is now encrypted.** On Windows, the text and images you copy
are encrypted on disk with a key that only your Windows account on this PC
can open. A history from an older version, or one copied to another PC or
Windows account, can't be opened: the app keeps it aside and starts a new
one.

- Updates are safer: everything the app reads about a new version is signed,
  so an older version can't be offered as a new one.
- Settings warns before your history is sent to a search server outside this
  PC, and asks once when you apply one.
- Arabic: texts read in the right order, and the tray menu, messages and
  errors are translated, with the right plural forms.
- Fixes: the tray menu stopped working after a language change, long errors
  covered the item count, Shift+Delete did nothing, and more.
- A portable copy keeps its window size and place in its own folder.
