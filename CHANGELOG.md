# Changelog

All notable changes to solstone-linux are documented here.
The format is based on Keep a Changelog (https://keepachangelog.com/).

## [Unreleased]

### Fixed

- when the solstone app restarted or updated, a journal page open in your browser said only "forbidden" and lost anything you hadn't saved. with your journal up to date, a page with unsaved changes now stays open. open your journal from the app again, then save on the page you left open. a page with nothing to save still says "forbidden".
- on Wayland desktops, "open your journal" could open your browser behind the solstone app, with only a brief notification or a taskbar highlight to show for it. your browser now comes to the front. the same goes for links in help.
- after you confirmed your first journal's mark, you stayed on the "your journal" page, where a notice could make it look like something was wrong. now you go back to home, which shows the memories that were waiting as they go in.
- home kept offering "create your journal" when there was already a journal on your computer that only needed connecting. it now offers "connect to your journal" and takes you to the page where you do that.
- the buttons for confirming your journal's mark had your desktop's own colors and shape. they now look like the app's other buttons.

## [2.0.89] - 2027-01-02

### Changed

- the browsers page no longer offers to discard pages that are waiting to go into your journal, and the `discard-browser-pages` command is gone. once they're in your journal, you can delete them there. pages your journal couldn't take can still be deleted in technical details.
- in languages other than English, the new status line "sync: connected" and the message that browser pages have run out of room show in English for now.

### Fixed

- the tray tooltip, `solstone-linux status` and `solstone-linux doctor` could say "up to date" while screenshots, notes or folder changes couldn't go into your journal yet. they now say "connected" instead.
- the status panel and the tray menu could say "all caught up" while you still had a folder or screenshots to set up again, or while files on a mounted drive you'd turned reading on for hadn't been read yet. they now say "connected" until that's done.
- the status panel, the tray, `solstone-linux status` and `solstone-linux doctor` could say "all caught up" or "up to date" while a recording, screenshot, note or folder file your journal couldn't accept, or an unreadable screenshot, stayed on this computer, or while a paused Google Takeout photos import still had photos left to bring in. they now say "connected" instead. folder files your journal turned down before this update aren't counted.
- a Google Takeout photos import you cancel no longer comes back as paused after a restart. if one you cancelled before this update shows as paused, choose "stop here" on its card in import.

## [2.0.88] - 2027-01-01

### Changed

- home now shows what's waiting for your first journal and, once it's connected, how many memories are still to go in. when no journal is connected, the solstone tray menu also offers "create your journal".
- in languages other than English, the wording the last update left in English, in screen settings, on the terminal page and in one Google Takeout photos message, now shows in your language. the new status line "nothing waiting to sync" shows in English for now.

### Fixed

- the status panel and the tray menu said "all caught up" on a newly connected journal before anything from this computer had gone into it. the panel now says "connected" and "nothing waiting to sync", and the tray menu says "connected", until something goes in. if you were already connected, you may see the new wording until your next memory goes in.
- the status panel and the tray menu no longer say "all caught up" while screenshots, notes or folder changes are held on this computer until your journal is updated. they say "connected" instead.

## [2.0.87] - 2026-12-31

### Changed

- in languages other than English, the new wording in screen settings and on the terminal page, and one Google Takeout photos message, show in English for now.

### Fixed

- if your pairing link is missing or invalid, the error now stays visible until you edit the link.
- after pairing, the app could still say "the solstone app can now connect to your journal" while offline. now the old message clears.
- before pairing, the Google Takeout photos card offered a retry that couldn't work. it now shows where to connect your journal.
- on GNOME, buttons in help could cover the instructions for reading recent logs. they now have room to wrap.
- the screen settings now explain when desktop activity continues during a pause. the terminal page now says that it covers only your tmux sessions, and that what the app takes in from them goes into your journal.
- clicking a source in the status list did nothing. now it opens that source's page. thanks @dvanduzer.

## [2.0.86] - 2026-12-30

### Added

- if your system language is Vietnamese, the solstone app and its terminal commands now show in Vietnamese.
- if your system language is Marathi, the solstone app and its terminal commands now show in Marathi.

### Fixed

- another program running under your account could send the solstone app one message that made it use up gigabytes of your computer's memory.
- for folders that are on or paused, the solstone app no longer rewrites its own saved folder file every few seconds when nothing in them has changed.
- after a disk error while saving browser pages, the solstone app could still treat the room for browser pages on this computer as full and hold back new pages until a later check. it now recounts how much room is used as soon as the partial save is cleaned up.

## [2.0.85] - 2026-12-29

### Added

- when the solstone app can't tell whether your screen is locked, such as on LXQt, the app now shows a standing notice on home that locking your screen won't stop screen, desktop activity, or browser intake, with a get help link and technical details.

### Changed

- folders you add or already have now leave out software packages (toolkits, code libraries and build output) by default. the setup preview and folder page list what's left out, with a switch to bring them in. files from them that are already in your journal stay there.
- in languages other than English, messages about window setup and automatic updates now show in your language.
- small wording fixes.

### Fixed

- another program running under your account could keep you from pausing the app or stop it from noticing when you locked your screen. the app could keep taking in your screen, desktop activity and browser pages for your journal, and sound too if you couldn't pause. a program running under another account on the same computer could also stop some of the app's desktop features, in some cases until you restarted it.
- in Hindi, Telugu, Burmese, Thai, Japanese, Korean and Simplified Chinese, when a journal mark couldn't be shown, its label could appear as missing-character boxes instead of text. it now uses your system fonts.
- on some desktops, such as LXQt, glow said to try again in a moment when waiting wasn't going to help. it now says the app can't tell when your screen is locked, and where to get help.
- after a disk error, new browser pages could stop reaching your journal, even after you restarted the app. this update prevents that, but doesn't repair a computer where it has already happened. for help, visit support.solstone.app.
- when you copied an old file into a folder you'd already turned on, it could show up years back in your journal. it's now dated by when the app finds it. files already in your journal keep their dates.

## [2.0.84] - 2026-12-28

### Added

- on some ubuntu and linux mint systems, if the solstone installer put the app in your home folder, and the journal window, glow or tiles need permission to open safely, you can now ask for one-time setup in "your journal". you can keep using the app while you decide.
- if the solstone installer set up just the app in your home folder, the app can now update itself on linux, even when your journal runs on another computer. new installs like that have automatic updates on unless you turn them off. for an earlier install like that, including one that moved from solstone for tmux, run `curl -fsSL https://solstone.app/install.sh | sh -s -- --components desktop --upgrade`, then run `solstone-linux update --automatic on`. if that last command refuses, visit support.solstone.app.

### Changed

- if you installed the system package, and the journal window, glow or tiles can't open, `solstone-linux doctor` no longer shows the command that turns on the package's window permission rules (AppArmor). for help, visit support.solstone.app.

### Fixed

- security fix. on linux, the helpers that display your journal could receive commands meant for the journal window.
- security fix. on linux, clicking a button in a tile could cut text or put it on your clipboard even if you didn't choose cut or copy.
- security fix. on linux, other apps could read text you selected in glow, even if you never copied it.
- security fix. if you turned off screen, audio or terminal while the solstone app was starting and closed the window, material from that source could still go into your journal.
- security fix. sound from a pause could turn up in your journal after you resumed. if you resumed quickly, part of your screen could too. pause now stops both before the app says it's paused.
- security fix. the solstone extension could keep taking in pages for your journal while your screen was locked or someone else was signed in. this could happen at startup or with "activity only" on and desktop activity off or paused.
- security fix. if you turned terminal off while moving from solstone for tmux, the move could turn it back on. it now stays off.
- on linux, if the app can't keep web content separate, "your journal" now shows which windows can't open. choose "check status" to try the checks again.
- on linux, if the solstone app stopped unexpectedly, you could lose several minutes of audio. audio is now saved on your computer every few seconds.
- in a folder you've added, a file your journal couldn't read could get stuck waiting. now just the file's details go into your journal, like its name and when it changed.
- if the solstone app stopped unexpectedly and restarted right away, part of your screen or audio could be missing from your journal. the app now checks for unfinished screen and audio files on your computer, even after a quick restart.
- when you moved from solstone for tmux, some terminal sessions could be missing from your journal. this could happen if a session name included a capital letter or a space. terminal session files that changed during the move could also be deleted from your computer.
- after a lot of browsing, new pages could stop reaching your journal even when no pages were waiting to sync.
- quiet sounds and short clips could be missing from your journal.
- restarting the app could lose browser pages waiting to sync. if you had removed a page from your journal, restarting could also stop new pages from reaching it. this update prevents both, but doesn't repair a computer where new pages have already stopped reaching your journal. for help, visit support.solstone.app.
- when you paused a download of your journal export, it could keep going. if you resumed right away, the download could start over. both are fixed.
- if an import stopped while copying a HEIC or HEIF photo, you could get an error when you tried to remove it. you can now remove the unfinished import.
- `solstone-linux doctor` now tells you when the journal window and glow or tiles fail for different reasons. if the sandbox can't start, it no longer tells you to uninstall the app and switch to a system package.

## [2.0.83] - 2026-12-27

### Added

- if your system language is Japanese or Korean, the solstone app and its terminal commands now show in Japanese or Korean.
- if your system language is Indonesian, the solstone app and its terminal commands now show in Indonesian.

### Fixed

- on some ubuntu desktops, glow and tiles could open in a blank window or show what was behind it. now the window shows its contents.
- on X11, if you closed your journal in full screen, it could reopen with the bottom of the window off the screen.
- with "choose photos with your journal" on, a photo the app couldn't open when you set up a folder could later go into your journal as a new photo. now your journal can only choose that photo if you scan older photos and the app can open it.
- while the app checked your Obsidian vault, the overall waiting to sync count could include notes even if the vault needed attention or your journal needed an update to receive them. now the count leaves them out.
- if the app couldn't save your choice when you turned off a folder, your screenshots or Obsidian, it could come back on the next time the app started. now the app tells you it couldn't save, and keeps trying while it's open.
- with "choose photos with your journal" on for a folder, a photo that was already waiting when you turned that on could still go into your journal whole. now only its details go, unless your journal asks for the photo.
- if part of a folder, such as a drive that was connected there on an earlier check, couldn't be reached when you turned on "choose photos with your journal", older photos there could later come into your journal as if they were new. if you turn it on now, your journal doesn't choose from them until you scan older photos.
- if the app couldn't read its list of your folders when it started, it could start with an empty list, and you'd have to add your folders again. now your folders come back once the app can read the list. if the list is damaged, you still have to add them again.
- when the solstone app was stopped, notifications could look off even if you had turned them on. the setting now reads "unavailable" until the app can check it.
- before you pair your journal, "kept on this computer" could show a partial size as the total. it now marks a partial size or says "unavailable" if it couldn't count anything.
- on some fedora computers, tiles and glow wouldn't open. now they do.
- on some debian computers, your journal wouldn't open. now, if it can't open in its own window, it opens in your browser.
- on some desktops, "pause" in the panel icon's menu could open with no choices in it. now the choices show.
- when your journal couldn't open from "open your journal" or Ctrl+1 to Ctrl+9, the app's window didn't tell you. now it does.
- if the app couldn't reach your journal right away when you chose "import once" for Claude Code or Codex, the last reply in a session could be missing.
- when you turn screen, audio or terminal off while the solstone app is starting, the app no longer repeats an earlier request to turn it on.
- if a file's name has characters that can't be read as text, choosing it could add a different file with a similar name, or nothing. now the app adds the file you chose to your journal.
- when you set up a folder again, you no longer see the message that nothing comes in until you confirm. files you already approved can still reach your journal.
- when audio alone couldn't be added to your journal, technical details called it "screen", even when you went to remove it. now it says "audio".
- on a computer that can't open tiles, the app no longer says a good tile link is wrong.
- when you undid an edit to a note in a folder you've added, put back an older copy, put back a note you had deleted, or edited a note around the time you renamed it, your journal could miss the change. it now gets the text that's in the file. if any of these already happened to a note, your next edit to it brings your journal up to date.
- in a folder you've added, if you edited a picture before it had gone into your journal, or cut a long note short, that file and others saved around the same time could get stuck waiting. now they go into your journal as usual.
- in a folder you've added, a chat saved as a text file could go into your journal as a note, even with transcripts turned off, if you edited or renamed it while your journal was offline. if your journal was offline or the solstone app had just started, a long one could go in as a document even if you hadn't changed it. now each version follows your choice for transcripts.
- if you paused a folder after choosing to bring in its older files, confirming turned the folder back on. now it stays paused, and the older files come in when you resume.
- `solstone-linux pause --minutes 0` no longer says "paused for 0 minutes". the pause lasts until you resume.
- some invalid sign-in links could leave you waiting for the browser to open. the solstone app now rejects those links.
- on some debian and opensuse computers, glow and tiles couldn't open, and on opensuse neither could your journal's own window. now they do.
- on ubuntu 26.04, glow and tiles couldn't open even when the solstone installer had installed the app as a system package. now they do, once you restart your computer.
- on ubuntu 24.04 and later, and on linux mint 27, glow, tiles and your journal's own window can't open when the solstone app is installed in your home folder, and your journal opens in your browser instead. now the glow page and `solstone-linux doctor` say so and give you a command that changes your install to the system package, where they open.
- if something else keeps glow or tiles from opening, the glow page and `solstone-linux doctor` now say why when they can, and usually give you a command that fixes it. before, glow only told you to try again.
- on some debian computers, the links on the help page didn't open. now they do.
- after you paired again, the waiting count could leave out files that were already waiting to sync. the count now includes them while you finish setting up the folder.

## [2.0.82] - 2026-12-26

### Added

- your journal can fill the screen, with a close button always in view. press F11 to start, and F11 again to go back to a window.
- new keys in home and your journal's window: Ctrl+W closes the one in front, and Ctrl+0 brings home to the front. with an up-to-date journal, Ctrl+1 to Ctrl+9 open its views in the order of its menu.
- after sunset, home now has a night sky with stars, and later in the night an aurora.

### Changed

- the title bar is gone from your journal's window. the background runs to the top edge, and you move the window by the empty strip beside its buttons.
- your journal's window opens at the size you left it.
- your journal's window no longer goes back a page or reloads when you press a browser key such as F5.
- on a computer with no desktop, a new install of the solstone app now keeps running after you log out, and starts when the computer does. before, it stopped when you logged out, and after a restart it stayed off until you logged in. if you already have the app there, `solstone-linux install-service` prints the command that does the same. if your home folder is encrypted and opens when you log in, the app still stops when you log out.

### Fixed

- security fix. if the solstone app stopped unexpectedly while your journal window stayed open, another program on your computer could have received a request meant for your journal. where linux allows it, the window now reserves its local address as long as the page is in memory.
- on GNOME, your journal's window now shows the solstone sun in the dock instead of a gear.
- small links like "‹ home" and "‹ back" are easier to read in light and dark modes.
- when you remove this computer in your journal, home now says "pair again", and you can pair it right there with a new link from your journal. before, home still said "connected".
- sometimes home closed by itself just as it opened. it no longer does.
- in light mode, the text on home's background is easier to read late in the evening. in dark mode, the icons on home's tiles now show from the start.
- in settings, when the app can't tell which window is in front, "unavailable" now appears in your language.
- you can now use the tab key to reach the controls in the side pane and the menu on the left. before, the keyboard skipped both.
- when you close your journal window and open it again, you can pick up where you left off, including what you were typing. this works with an up-to-date journal while the app can keep the page in memory.
- when you turn on audio, it now starts right away instead of up to five seconds later, and the audio tile says "checking…" until it's ready. before, the tile said "unavailable" at first, as if something was wrong with your sound.
- if you turned on audio during a pause that kept desktop activity on, the audio after you resumed could start with a few seconds of silence, which put it out of step with your screen. now it starts in step.
- in a narrow window, buttons on the help and import pages now move to a new line instead of pushing the page past the edge.
- counts and file sizes now use your language's separators, such as 86,9 MB in German.
- the columns in `solstone-linux doctor` now line up in Spanish, Italian and Brazilian Portuguese.
- when your journal can't take a file you import, the reason now shows in your language. before, it showed in English.

## [2.0.81] - 2026-12-25

### Fixed

- if a tile failed to open and you tried again right away, the app could ignore the second click. now the app tries again and tells you if your journal is busy.

## [2.0.80] - 2026-12-24

### Added

- if your system language is Portuguese, the solstone app and its terminal commands now show in Brazilian Portuguese.

### Changed

- if your system language is Spanish, French, German or Italian, wording across the solstone app and in its terminal commands is corrected and reads more naturally. a few lines in Simplified Chinese are corrected too, mostly on the import page.

### Fixed

- where there is just one, the solstone app now says "1 item", "1 file" or "1 day" instead of "1 items", "1 files" or "1 days", and commands such as `solstone-linux status` say "1 segment" instead of "1 segment(s)".
- dates in folders and on the import page now follow the app's language, with the month written out: "december 22, 2026" in English.
- when you move solstone for tmux in, `solstone-linux terminal status`, `status` and `doctor` now say in words why a new terminal history started and what the app is waiting for, instead of showing codes.
- in some languages, the note that a folder overlaps with another folder, your Obsidian vault or your screenshots folder now reads right.
- in German, Spanish, Hindi, Italian and Telugu, `solstone-linux --help` now shows on, off and status exactly as you type them.
- when you log out, the solstone app now stops right away. before, it could take up to about five seconds.

## [2.0.79] - 2026-12-23

### Added

- you can now choose whether the solstone app starts when you log in to your computer. it's on until you turn off "start at login" in "this computer", or run `solstone-linux start-at-login off` in a terminal. updates keep your choice.

### Changed

- if your system language is Telugu or Simplified Chinese, wording on import, pairing, status, log and terminal text has been corrected.
- if your system language is German, Spanish, French, Hindi, Italian, Burmese, Telugu, Thai or Simplified Chinese, these now show in it: the pairing lines about your journal's network view, the `solstone-linux doctor` warning that your desktop won't let Firefox (snap) start the app, the line saying the app starts when you log in and the message that another copy of the app is already running. a few new lines, mostly about start at login, are in English for now.

### Fixed

- while checking your screenshots folder, the solstone app no longer re-reads unchanged non-screenshot PNG images when your desktop's recent-files list changes, and does less repeated work when nothing has changed.
- in the background, the solstone app no longer keeps asking screen-lock or idle services that aren't running on your desktop, and cuts back repeated session and display checks.
- on a desktop that can't show a panel icon, the solstone app stops refreshing it until one is available. when a panel icon is shown, it updates only when what it shows changes. the app also reuses unchanged local status files instead of re-reading them on every check.
- when the solstone app is stopped in the background, its open window checks less often whether the app is running. while your desktop reports the window as minimized, it stops waking up to refresh. the window also stops re-reading local settings during a resize, and reuses live status for Obsidian, screenshots, and folders instead of re-reading their local status files while the app is running.
- when Claude Code and Codex are off, not importing, and have nothing waiting to sync, the solstone app pauses its background check for them after pairing instead of re-checking every five seconds. that check resumes when you turn one on or start a one-time import.
- when Obsidian is off, the solstone app no longer wakes up every two seconds to check it. when Obsidian is on and no note changes are waiting to finish, the app no longer re-checks its local Obsidian files every two seconds.

## [2.0.78] - 2026-12-22

### Changed

- the solstone icon in your app menu and dock now has a see-through center instead of a cream one, and its sun is slightly larger.
- "this computer" now says so when the solstone app is set to start at login.
- when you pair this computer, the solstone app now says "network view" for the part of your journal it used to call the "network app".
- if your system language is german, spanish, french, hindi, italian, burmese, telugu, thai or simplified chinese, the labels added or reworded in 2.0.77 now show in it. the new login line on "this computer" is in english for now. the pairing lines that now say "network view" and the `solstone-linux doctor` warning that your desktop won't let firefox (snap) start the solstone app have gone back to english for now.

## [2.0.77] - 2026-12-21

### Changed

- on a new installation, the welcome screen now has a plain background and the solstone logo. from it, "i already have a journal" opens a connect screen of its own, and the button that connects your journal now reads "connect" instead of "pair a device".
- until you connect a journal, "add more", screenshots and folders now offer "create your journal" beside "connect your journal".
- the solstone app now starts in the background when it isn't running and you choose "let's start remembering", open the connect screen, or turn on screen, audio or terminal. it also starts at each login to your computer, as "start the solstone app" does.
- if your system language is german, spanish, french, hindi, italian, burmese, telugu, thai or simplified chinese, more of the app now shows in it instead of english. the labels new in this release are still in english in those languages.

### Fixed

- after you turned screen on, the solstone app could wait up to five seconds before screen intake started, and the tray's hover text read "idle (screen inactive)" meanwhile. screen intake now starts right away, and the tray reads "waiting for screen intake" while it starts, including while a screen sharing prompt is open.
- on a new installation, the welcome screen no longer cuts off text or buttons in small windows. home no longer shows "status unavailable" or repeated "not running" messages while the solstone app is starting, and before you connect a journal it no longer shows empty counters or empty headings.
- smaller fixes: `solstone-linux doctor` now reports `systemd --user` as failed when `systemctl` can't connect to it, and reports systemd states such as degraded or starting as warnings. the bar at the bottom of home that shows your journal now opens the "your journal" page. the screenshots page explains when its folder is gone or unreadable, even when it has no name to show for it.

## [2.0.76] - 2026-12-20

### Changed

- audio and screen now have separate switches on home. both start off on a new installation, and an installation that already has them on keeps them on. turning off screen stops desktop activity with it and leaves audio as it is. if you decline screen sharing, home now says which of audio or desktop activity is still on.
- on a new installation, the solstone app now opens with a short welcome. your memories wait on this computer until you connect your journal, and home shows what's waiting.
- until your journal is connected, screenshots and folders can't be set up, so you only choose how far back each one reaches once.
- connecting your journal now starts with two choices, "create your journal" and "i already have a journal". "show me where" above the pairing link opens a short guide to the "pair a device" button in your journal's network view.

## [2.0.75] - 2026-12-19

### Changed

- the Claude Code and Codex sources now also take in each session's last reply, once the session has been quiet for 30 minutes. before, a reply went into your journal only with the next thing you typed, so the answer that ended a session was left out. the last reply of a turn you stopped yourself, one still waiting on a tool, or one a script or a schedule started stays out, and so do error and limit notices from Claude Code. this needs your journal to be up to date, and once it is, sessions still in Claude Code's or Codex's own logs get their last replies too. thanks @dvanduzer.
- the glow guide, which appears the first time you open glow and again from glow settings, now shows four short animations: opening a glow, typing instead, returning to voice and finishing. hover or click one to play it, and you can pause them.

### Fixed

- security fix: the web engine the solstone app bundles for your journal's window and for pinned tiles on linux is now WebKitGTK 2.54.5. the previous engine had flaws a crafted web page could use to crash it, corrupt its memory or run script as another page. your journal can't tell whether that happened. install this version, and reopen your journal's window and any open tile, to get the new engine.
- a pinned tile you removed or updated while it was open used to stay open until it next read your journal. it now ends within about 30 seconds, and its window says the tile closed.
- when a deleted Obsidian note is missing on two checks in a row before a five-minute segment closes, the solstone app now drops all waiting changes for it from any still-open segment (before, changes waiting in an earlier open one could still go into your journal). a note not yet in a closed segment stays out of your journal; for one already in a closed segment, only a removal notice for its last included name and folder goes into your journal instead, and earlier memories stay. segments already closed and waiting to sync are unchanged.

## [2.0.74] - 2026-12-18

### Added

- once your journal is updated, you can pair with it on a newer connection, confirming your journal's mark before pairing finishes. existing pairings keep working without changes.
- on the newer connection, you can disconnect this computer from your journal in the solstone app window even while your journal is offline, then pair again. anything still waiting goes to the journal you pair next.

### Fixed

- longer glows now reach your journal in five-minute sections. within each section, your speech stays together until you stop the microphone or type.

## [2.0.73] - 2026-12-17

### Fixed

- in your journal's window on linux, screen frames could appear dark instead of showing the image on some graphics setups. this resolves it.
- in import, folder check banners and status lines could show internal label text instead of "folder" or "just now" when a folder name or check time wasn't available. they now show the right text in your language.

## [2.0.72] - 2026-12-16

### Added

- when Claude Code or Codex session logs are in their usual places on this computer, the solstone app for linux now offers each as its own source under "add more" and from the command line. once your journal is updated, you can import your existing history one time, or keep the source on for both existing and new sessions. only what you typed and the reply before it go into your journal (Claude Code prompts older than its kept transcripts arrive without replies), while tool output and non-interactive or SDK sessions stay out.

### Changed

- the terminal source now appears only when tmux is running on this computer or terminal is already turned on.

### Fixed

- "import details" and "how scanning works" under Google Takeout photos now stay open instead of closing on their own every few seconds, and the window does less work when nothing has changed.
- the window now pauses refreshing status when your desktop reports it as minimized and catches up when you bring it back. it also does less work while open.
- in folders you've added, the app no longer rereads unchanged skipped files or PNG images every few seconds while those folders are on or paused.

## [2.0.71] - 2026-12-15

### Added

- the "this computer" page has a notifications section. once your journal is updated, it opens your journal's notification history and can show new notifications as desktop banners. banners stay off until you turn them on.

### Fixed

- recent imports now show when a file reached your journal and only mark it complete or failed once your journal confirms the outcome, instead of marking every file as already in your journal.
- audio now keeps working when only a microphone or only computer sound is available, and the screen card no longer says audio is on when audio is unavailable, or when screen is off or paused.
- if you cancel the Wayland screen-sharing prompt, the app now waits for you to choose "try again" or turn screen off and back on instead of opening the prompt again in the background. when the app can't reach your desktop or save desktop activity, the screen page now offers "try again".
- the terminal card no longer shows as needing attention during brief initial restarts, and the terminal page now explains when tmux is missing or terminal intake can't stay running, with a "try again" button.
- the browsers card stays out of the way until you connect the solstone extension, waking from sleep no longer falsely marks browsers as needing attention, and when local space for waiting browser pages fills up you can discard them from the browsers page.
- the Obsidian card no longer flags notes that couldn't go into your journal as needing attention. when Obsidian needs attention, you can choose "try again", switch to another folder if your vault can't be read, or turn Obsidian off without restarting if the app can't open its local Obsidian files.
- retrying a folder that's still in setup now rechecks it so attention clears once it's reachable again, and a single slow folder scan no longer asks for attention right away.
- an unreadable screenshots folder now shows as needing attention on the screenshots card, with a "try again" button on the screenshots page.
- before asking for attention, imports now retry automatically on brief timeouts, when your journal is busy, or when an unfinished transfer expires or doesn't arrive intact. if imports on this computer couldn't be read, you can choose "try again" instead of restarting, and import issues stay on the import card without altering the journal status in the window.
- Google Takeout photo runs with no photos or an older journal no longer show as needing attention, while a missing or changed export or a journal error during scanning does.
- the tray icon now shows when any source needs attention, and the tray menu lists every source that needs attention and opens straight to it.
- sync status across the window, tray menu, and status command now counts only finished items waiting to sync from your active sources. the window and tray show syncing only while items are going into your journal (with an orange pulse in the window) and calm waiting between transfers, and status in the window lists which sources have items waiting under "what is waiting".
- screen, browser, and terminal items your journal can't take or that couldn't be finished stay out of waiting counts and normal status views. you can inspect them and remove one from this computer inside technical details in the window (unfinished items and held terminal items also appear in doctor).
- when your journal is unreachable, not yet paired, or no longer paired with this computer, the app now rests instead of waking up repeatedly.
- the window no longer stays stuck in dark mode when your desktop switches back to its default setting, and no longer checks your desktop's appearance four times a second.

## [2.0.70] - 2026-12-13

### Added

- once your journal is updated, choose "open glow" from the solstone tray menu to speak or type a thought into your journal.
- in import, you can check Downloads or another local folder for exports your journal supports. the app reads file lists inside ZIP files on this computer. you can check once or turn on repeat checks. you choose what to send.
- you can now bring Google Takeout photos into your journal from import in the solstone app for linux, once your journal is updated. the solstone app scans ZIP or TGZ parts or an unpacked export in place without copying the whole archive, and only small copies of the memorable photos your journal chooses come in. your export stays where it is as your main copy.

### Fixed

- in folders you share, the solstone app for linux now skips the contents of a recognized Whisper or Fireflies export if a line is too long for your journal to read.

## [2.0.69] - 2026-12-11

### Fixed

- with screenshots off or not yet set up, the app no longer rechecks where your screenshots folder is hundreds of times a second.

## [2.0.68] - 2026-12-10

### Changed

- the "photos in this folder" settings for a folder you've added now show in your language when the app uses one of its nine additional languages, instead of in English.

## [2.0.67] - 2026-12-09

### Fixed

- on KDE Plasma with Wayland, the app now stops taking in your screen when you've been away for a while, so an unattended screen no longer goes into your journal.
- on GNOME, if logging out and back in left the solstone app running but out of reach, it now restarts itself on your new session, so links and the panel icon reach it again, and your screen goes back into your journal.
- opening a link from your browser to return to the solstone app on linux now brings up the app or your journal (keeping your current page if your journal's window is already open) instead of saying the link isn't valid.
- choosing "open your journal" while your journal's window is already open now brings that window to the front and keeps your place instead of reloading from the start or closing the window during a brief connection drop.
- on Wayland, a desktop that stops responding for a while no longer makes the app quit and restart, which also closed your journal's window if it was open.

## [2.0.66] - 2026-12-08

### Added

- the solstone app on linux now follows your system language across nine additional languages: Latin American Spanish, German, Italian, French, Thai, Hindi, Telugu, Burmese, and Simplified Chinese.

### Fixed

- the cards on the app's home page can now be reached with the tab key and opened with enter or space, and screen readers can open them too. a screen reader now names the switch on a card by the card's title.

## [2.0.65] - 2026-12-07

### Fixed

- when this computer's access is revoked while idle, the solstone app now stops sync without waiting for something new to go into your journal.
- files in a folder you added no longer reach your journal late after the app finishes checking the folder.

## [2.0.64] - 2026-12-06

### Changed

- your journal's window now uses its mark as the title instead of "solstone". it also keeps things on this computer, like tips you've dismissed and where an import left off, across reopens and restarts while the same pairing stays active, and clears them when you pair again, the pairing is removed, or this computer's access is revoked.

### Fixed

- after you sign in to a service or cancel, the browser tab now tells you to go back to your journal to see the result. it used to say you had signed in even when you cancelled.

## [2.0.63] - 2026-12-05

### Added

- "add more" now opens a searchable pane for turning on sources on this computer and choosing files to import. once your journal supports it, the same search also covers sources that connect to your journal and importers for your other apps, opening the right page in one click. with that support, it also shows sources for your other devices and which devices use them.
- when Obsidian hasn't been set up on this computer and a local vault is found, the app's home page offers a dismissible card to set it up. if this computer is paired, the card waits until your journal supports it and confirms no other paired device already brings in Obsidian.
- once your journal supports it, imports waiting for review there also show up in the import pane and tile, with a button to open them in your journal.

### Changed

- the home page now keeps terminal, browsers, Obsidian, screenshots, and folders inside "add more" when they're off or not yet set up. once you have several sources active, any of those five that are on or paused with nothing needing attention tuck under an expandable list. if one needs attention, it moves back onto the home page on its own.

## [2.0.62] - 2026-12-04

### Changed

- when your journal is up to date, the solstone app adds protection against future quantum computers when setting up an encrypted connection to it. older journals still work.

## [2.0.61] - 2026-12-03

### Added

- when you open an invite link to a shared space and your journal can't open it yet, the invite now stays saved on this computer, so it doesn't need to be sent again. the solstone app shows it on its "your journal" page, with "try again" and "discard invite". once your journal is updated, choosing "open your journal" in the solstone app picks the invite back up.

### Fixed

- removing a folder now takes it out of the solstone app. before, confirming the removal closed the app's window and left the folder in place, with new files in it still going into your journal.

## [2.0.60] - 2026-12-02

## [2.0.59] - 2026-12-01

### Fixed

- when a pairing link lists several addresses, pairing now starts trying the next address much sooner if an earlier one doesn't answer, and gives up much sooner if none of them answer.

## [2.0.58] - 2026-11-30

### Added

- folders on cloud drives like Google Drive through GNOME Online Accounts, and on drives mounted with rclone or sshfs, now have a per-folder switch, off by default, to let the solstone app read matching files and add them to your journal. turning it on asks you to confirm before anything starts, showing how many files and roughly how much data are waiting when there are files to read, and turning it off stops further reads right away. while it's on, the app reads only files that could match the kinds and date range you chose, a few files at a time. it holds off while paused, sleeping, on a metered connection, or in power saver mode, and removes each temporary copy as soon as the file is in your journal (any copy the mount caches itself stays until the mount clears it).

### Fixed

- cleanly unmounting a drive no longer reports the folder's files as removed in your journal. a mounted folder or a folder on a cloud drive shows as unmounted until the drive comes back, and a stalled mount times out without holding up your other folders.

- while a folder is sending files to your journal, its progress updates as each group of files arrives.

- in your journal's window, exporting service logs and saving your backup recovery key to a file now open a save dialog. before, clicking them did nothing.

- pairing with your journal after the pairing window has closed now tells you the window closed, instead of saying pairing didn't go through in the app or that the app couldn't connect to your journal on the command line.

## [2.0.57] - 2026-11-29

### Fixed

- when your journal is too old for folders, choosing a facet for a folder now asks you to update your journal first, instead of saying your journal is offline.

## [2.0.56] - 2026-11-28

### Added

- when your journal is up to date, you can now share any folder on your computer with your journal from the folders tile in the app's window. choose what kinds of files to bring in (notes, documents, transcripts, screenshots, photos, or names and details for other files), and tie a folder to a facet in your journal if you like. choose how much older history to bring in and preview it before anything goes into your journal, and pause or turn off each folder on its own. files stay where they are on your computer, unfinished downloads wait until they finish, and pausing a folder holds syncing without skipping changes until you resume. if you pair the app with a different journal, changes still waiting to sync go into the journal whose mark you confirm unless the folder is paused, and you choose how much older history to add to that journal.

## [2.0.55] - 2026-11-27

### Added

- when your journal is up to date, exporting it in its window now lets you pick where to save the copy first, streams it straight to disk while holding off automatic idle sleep, and checks the file before finishing. if a connection drops, your computer sleeps, or you pause the save, you can resume where it left off. when it's done, you can reveal the saved copy in your file manager.

### Fixed

- terminal now marks every tmux session you've listed in `output_sessions`, even while you're using it, so your journal, once it's up to date, can tell an agent's work there from yours. thanks @dvanduzer.
- on a slow connection, a large import could keep timing out on the same piece. now when a piece times out, the app checks what your journal received, and if that piece didn't arrive, the app can try a smaller one.

## [2.0.54] - 2026-11-26

### Added

- when your journal is up to date, large files you choose or drop on the app's import page now send in pieces so a transfer picks up where it left off after a network switch, restart, or sleep instead of starting over. the import tile and the app's import page show how much your journal has received and when a transfer is paused, and the import page lets you cancel an unfinished transfer.
- the solstone app on linux now also opens `https://go.solstone.app/j` journal links handed to it directly, such as with `solstone-linux window`, taking you to that place in your journal.

## [2.0.53] - 2026-11-25

### Fixed

- while an import is sending to your journal, the solstone app now asks linux not to put your computer to sleep on its own, and still lets your screen lock as usual. if you put your computer to sleep, the app pauses sending and starts again once your computer wakes.

## [2.0.52] - 2026-11-24

### Fixed

- on Wayland, the panel icon now appears as soon as the app starts instead of waiting until you answer your desktop's screen-sharing prompt, and opening the app's window while that prompt is open shows your sources instead of saying status unavailable. while the prompt is open, the screen tile reads as checking, and opening settings, opening your journal, or quitting from the panel icon works right away.
- opening the app's window or its settings from the panel icon now works after your computer restarts. before, it said "the window couldn't start" until you restarted the app.
- the deb and rpm now recommend GStreamer's PipeWire plugin, which screen intake needs on Wayland, so installing the deb with apt, or the rpm with dnf, brings it along. if a plugin that screen intake needs is still missing, the app now tells you once per run instead of failing quietly.
- when screen intake can't start, the screen tile no longer reads as on. if a GStreamer plugin is missing, the screen tile and panel icon show needs attention right away, and the screen page names what's missing. after installing the plugin, choose "try again" on the screen page without restarting the app. if screen sharing isn't allowed or screen intake can't start for another reason, the app tries again first, then shows needs attention with "try again" on the screen page.
- empty audio and screen recordings left behind when intake stops early or the solstone app recovers after an interruption are now removed so they don't go into your journal.
- screen readers on the import page now name the file on each row's review, send again, try now, and remove buttons.

## [2.0.51] - 2026-11-23

### Added

- the import tile on the app's home now shows how your imports are going while something is happening: waiting, sending, ready to review, or needs attention. when nothing is going on, it stays quiet.
- the app's import page now lists your latest files that reached your journal in the last day under recent. choose one to see its import in your journal.

### Changed

- with your journal up to date, a file your journal asks you to check before its import starts, like an Apple Health export, now waits on the app's import page as ready to review instead of showing a problem to try again. choose "review in your journal" to preview and start it there. if the copy waiting in your journal expires, choose "send again to review".

### Fixed

- on Ubuntu, when the system stops your journal's window from starting, the app now opens your journal in your browser instead.

## [2.0.50] - 2026-11-22

### Added

- with your journal up to date, signing in to ChatGPT on the thinking page in your journal's window now finishes on its own after you sign in through your browser, even when your journal runs on a different computer. there's no address to copy and paste.

### Fixed

- the updates page no longer says the app doesn't update itself. with automatic updates on, the app updates along with your journal when the solstone installer set up both on this computer. otherwise the installer's `--upgrade` still updates it.
- on the Obsidian page, another device's state and the time beside it no longer split across two lines when the device's name is long.

## [2.0.49] - 2026-11-21

### Added

- on the app's import page, choose "more imports" to open your journal's import page. with your journal up to date, files you pick or drop there keep going into your journal after you close its window.
- if Obsidian is off or you haven't set it up on this computer, its tile can name another device that has Obsidian set up for your journal, and show its state. open the tile to see the full list or choose a vault on this computer.

### Fixed

- on Btrfs, `solstone-linux status` and `solstone-linux doctor` could say the app wasn't running when it was. this release resolves that.

## [2.0.48] - 2026-11-20

### Added

- your journal now opens in its own window on linux. opening a journal link takes you to that place in the window. if the window can't start, the app opens the same place in your browser.
- importing a HEIC or HEIF photo through the solstone app on linux now converts it to JPEG on your computer while keeping the date it was taken and its orientation. if your computer can't convert a photo, the app says so and doesn't add it to your journal.

## [2.0.47] - 2026-11-19

### Fixed

- a session named in `output_sessions`, such as an agent's, is no longer taken in again each time it writes something that leaves the screen as it was. before, a session left as it was overnight could come back in your journal as the same new memory, over and over. thanks @dvanduzer.
- when the solstone app isn't running, its window now shows "start the solstone app" at the top of the home page. before, after a package install the window could only say it couldn't read the app's status, with no way to start it.
- when your journal can't be reached and nothing is waiting to go into it, the window now says "offline". before, the status at the top of the home page was blank.
- the home page now shows when the solstone app has stopped. before, the window could still say "connected" and show sources as on after you quit.

## [2.0.46] - 2026-11-18

### Fixed

- `solstone-linux terminal status` now lists a terminal setting such as `output_sessions` left at the top of `config.json` as an ignored setting, and the install guide shows where it goes, inside `terminal_settings`. before, it was ignored without a word. thanks @dvanduzer.

## [2.0.45] - 2026-11-17

### Added

- after a package install, you can start journal setup from the app's "your journal" page. setup opens in your browser.

### Fixed

- when Konqueror is your default browser, your journal now opens in it. before, Konqueror opened to its start page.
- updating with the installer or `solstone-linux install-service` no longer starts the solstone app if you quit it. if the app is running, it still restarts on the new version.
- a journal link now opens from browsers that hand it over in a slightly different form. before, the app said the link wasn't valid.

## [2.0.44] - 2026-11-15

### Added

- under "help", "report a problem" opens a support page with the app's version, your journal's version, your linux version and the app's status filled in. you edit and send it there. nothing is sent before that.

- when your agent gives you a journal link, opening it takes you straight to that place in your journal, in your browser.

### Fixed

- on a minimal ubuntu or fedora install, which leaves out documentation, the package now keeps the licenses for the solstone app, its font and the software it's built with.

## [2.0.43] - 2026-11-14

### Changed

- the solstone app no longer rewrites several of its own files every few seconds when nothing in them has changed, and its window does less while it's minimized. that's easier on your battery and your drive.

## [2.0.42] - 2026-11-13

### Added

- choose "screenshots" on the home page to bring the screenshots you take on this computer into your journal, each at the minute you took it. you choose how far back to start, and only what the solstone app can tell is a screenshot comes in. they come from your Screenshots folder, or one you choose.

### Fixed

- when imports still on this device aren't going to your journal, the import page now says just that. before, it said they wouldn't go on their own, but an import your journal turned away goes again on its own once your journal is updated.

## [2.0.41] - 2026-11-13

### Fixed

- when you pair from the app's window, with a new journal or your journal again, your Obsidian notes go into it, as when you first turned Obsidian on. before, only notes you changed afterwards reached it.
- when you add a file the app can't take, such as a video, it's now named, with the reason, under the line that says what was saved, instead of being listed under "on this device", where you had to remove it.
- a switch you flip on the screen or terminal page, or under "this computer", no longer goes back on its own now and then.

## [2.0.40] - 2026-11-12

### Added

- choose "import" on the home page to add PDFs, audio, images and text to your journal. the page shows what's still on this device and why anything needs attention.

### Fixed

- the screen and terminal switches, on the home page and on each one's page, now turn screen or terminal on or off right away. before, the change waited until the app next started, so screen, audio, desktop activity or terminal could keep coming in, and going into your journal, while its tile said off.
- with "start paused" on, the home page no longer says "paused until you resume" after you've resumed.
- once you're paired, the bottom of the home page shows your journal's mark and its two words instead of two orange squares.
- in Brave, the solstone extension now reaches the solstone app on this computer.
- the "draw cursor" and "start paused" switches under "this computer" now save when you flip them, instead of going back on their own.
- "updates" was empty. it now shows the app's version, your journal's version once the app knows it, and how to update.
- "help" now looks like the rest of the window. it shows the app's version, and on a desktop with no panel icon it has "quit solstone", which stops the app and closes the window.
- the screen tile says "activity is still on" only while desktop activity is going into your journal. before, with "activity only" on it said "with audio", and while paused it said "activity is still on" even when desktop activity was paused too.
- on Obsidian's page, "choose a folder" and "turn off" did nothing. now they work, each vault the app finds on this computer is listed with "use this vault", and "turn off" no longer shows while Obsidian is off.

## [2.0.39] - 2026-11-11

### Changed

- the window looks new. it opens on a tile for each source: screen, terminal, browsers and Obsidian. each tile shows whether that source is on, and screen and terminal have their switch right on the tile. beside the tiles, "status" shows how much has come in from each source so far, and when the last of it came in. a tile opens that source's page, and the screen page holds the desktop activity settings and their "save settings". pairing with your journal is under "your journal" on the left, and recent logs are under "help".

### Fixed

- terminal no longer adds another `_` after the ☼ in tmux's status bar each time it starts when the app runs without a UTF-8 language setting, and tmux session and window names with accented letters or symbols come into your journal as they are, instead of with `_` in their place. the next start clears the extra `_`s from the status bar.

## [2.0.38] - 2026-11-09

### Fixed

- if something other than the app removes the copy of a note that's waiting to go into your journal, the app takes that note in again from your vault and it goes into your journal, instead of holding up the notes behind it until the app restarts.
- if your journal doesn't take Obsidian notes yet, the app now waits for your journal to update before checking whether it already has a vault with this name from another device, so you're still asked about it after the update.

## [2.0.37] - 2026-11-08

### Added

- Obsidian is now a source. in the solstone app's settings, pick a vault or choose a folder, and every note in that vault goes into your journal, then each one as it changes. your vault stays as it is.
- the app can now take in your tmux sessions, and all of it goes into your journal. it's off until you turn it on, in settings or with `solstone-linux terminal on`, and needs tmux on this computer. it uses this app's connection to your journal, and works over SSH and with no desktop.
- if solstone for tmux is on this computer, turning terminal on asks first, then moves it in. what it still has waiting goes into your journal through this app, anything that can't go stays on this computer, and solstone for tmux stops for good.
- `solstone-linux desktop-capture off` turns off screen, audio and desktop activity. the window has the same switch.

### Changed

- the app now starts when you log in to this computer, over SSH too, not only with your desktop. screen and audio still follow only your own desktop session, while it's the one in front.
- on a computer with no desktop, the app runs without GTK. the window still needs GTK 4.6 or newer.

## [2.0.36] - 2026-11-07

### Changed

- the window's "help" tab now says "need a hand? reach us." instead of "reach a human." an AI agent reads your request and drafts our answer, and a person at sol pbc may read it too.

## [2.0.35] - 2026-11-06

### Changed

- the empty "your · journal" mark in the window is now easier to see.

## [2.0.34] - 2026-11-05

### Added

- when the app isn't paired yet and your journal is running on this computer under your account, the window's "journal" tab says it found your journal, and one press connects. the app verifies the mark itself, so there's no link to handle and no mark to compare.
- choosing "open in the solstone app" on a pairing link's page now opens the window with the link filled in. pairing still waits for you to press "pair a device" and compare the mark.

### Changed

- the first item in the panel icon's menu now reads "open solstone", which opens the window. its settings menu adds "open settings", which opens the window at its settings tab, and "open config.json" stays beside it.

### Fixed

- after you confirm your journal's mark in the window, the pairing link field clears so the used link is no longer left there.

## [2.0.33] - 2026-11-04

### Added

- when something other than your journal answers, the window now tells you and shows what answered beside your journal's mark, to compare.

### Fixed

- security fix: opening your journal on linux no longer leaves a reusable link in the browser's command line that another account on this computer could use to access your journal. each link now works once, for a short time. if you installed a package or the archive by hand, run `solstone-linux install-service` to restart the app on the new version.
- the connection status now follows your journal closely without flickering. connected now means your journal answered within about the last 30 seconds, so a journal that stops answering shows as offline about then, instead of minutes later. one slow answer no longer reads as a drop, and a status check no longer flashes "syncing".
- when this computer loses its network and your journal stops answering, the status says offline at once. after this computer wakes or its network comes back, the app checks at once instead of waiting for its next retry. the network part needs NetworkManager.
- when your journal stops answering, `solstone-linux status` no longer says it's receiving, and the window no longer keeps saying it's checking status or moves "last delivery" forward. when this computer needs pairing again or the solstone app needs an update, the window now says it needs attention and how to find out what to do.

## [2.0.32] - 2026-11-03

### Fixed

- this is a security fix. someone who got you to use a pairing link they had swapped could pair this computer with something that isn't your journal, while showing you your own journal's mark, so the check would have looked right. what you shared with the solstone app, like your screen and audio, would then have gone to them instead of your journal. the solstone app now refuses a link when what answers claims to be a different journal from the one the link points to, before it asks you anything or saves anything. a swapped link that doesn't make that claim still reaches the mark question, showing its own mark, so if it doesn't match your journal's, answer no. if you paired before this update, install it, restart the app (after installing a package or the archive by hand, `solstone-linux install-service` does that), then compare the mark in the app's window or `solstone-linux status` with the one in your journal's network app. if they don't match, this computer isn't paired with your journal, and what you share keeps going to whatever it's paired with until you pair again with a fresh pairing link from your journal, which replaces the old pairing. if the app says it's waiting for you to confirm your journal's mark, run `solstone-linux confirm`. if `confirm` says it couldn't verify, type cancel, then pair again with a fresh pairing link from your journal.
- on a computer that's already paired, setup with the wrong --mark words no longer says this computer isn't paired. it says the words didn't match and that your current pairing stays in use.
- after you stop at the mark question, the window and tray now say it's waiting for your answer, instead of asking you to pair again. answering no while you're already paired no longer says you aren't.
- setup now asks for the pairing link at a terminal, and goes on when you press enter.

## [2.0.31] - 2026-10-28

### Changed

- while the solstone app takes in your screen, it goes into your journal at one picture a second. "screen frame rate" is gone from settings, and if you'd raised it, it goes back to one a second.

### Fixed

- the solstone app now has the solstone extension stop taking in pages for your journal while your screen is locked, or while you're not signed in at your desktop, for example while the login screen shows or someone else is signed in. the locked-screen part needs a desktop that reports its lock screen, as GNOME and KDE do.

## [2.0.30] - 2026-10-27

### Fixed

- when "copy" in the panel icon's "about" menu couldn't copy your versions because wl-clipboard, or xclip on X11, wasn't installed, its message now names the one to install. the deb and rpm now recommend both, so installing the deb with apt, or the rpm with dnf, brings them along.

## [2.0.29] - 2026-10-26

### Fixed

- with "activity only" turned on in settings, starting the solstone app while you're not signed in at your desktop, for example while the login screen shows or someone else is signed in, no longer leaves a short segment in your journal that holds only a note that you were away.

## [2.0.28] - 2026-10-25

### Changed

- if you set up before this version, desktop activity and window titles now go into your journal whenever the solstone app takes in your screen, even if you'd turned them off. web addresses stay off unless you'd turned them on. if you want any of them off, turn them off again in settings and they stay off.
- desktop activity now comes on whenever the solstone app takes in your screen: starting the solstone app starts both, pausing pauses both, and all of it goes into your journal. window titles come on too. web addresses come on when you turn on their switch in settings, which also turns on desktop accessibility. you can still turn desktop activity, window titles or web addresses off in settings, and you can choose to keep desktop activity on while you pause.

## [2.0.27] - 2026-10-22

### Fixed

- on Wayland, if the solstone app stops or restarts while screen sharing is still starting, for example during an update, your desktop now keeps the screens you chose to share instead of asking again. systemd also no longer reports that stop as a failure. thanks @dvanduzer.

## [2.0.26] - 2026-10-21

### Added

- desktop activity can now include the app in front and its window title on KDE Plasma and Sway, and web addresses in Firefox, for your journal. Firefox addresses are unavailable while more than one Firefox window is open. web addresses have their own switch in settings; turning it on also turns on desktop accessibility. if you turned on web addresses before this update, turn them on again in settings.
- the solstone app now comes for 64-bit ARM (aarch64) computers too: a deb, an rpm and a portable archive, beside the x86_64 ones. `scripts/install.sh` installs the aarch64 archive on an aarch64 computer.

### Fixed

- security fix: if you use the relay, the solstone app no longer accepts relay certificates issued through emSign certificate authorities whose private keys are now public. before, someone between your computer and the relay could have posed as the relay and seen your computer's relay token. what goes to your journal travels inside a second encrypted connection that ends at your journal, so they could not read it.
- in settings, the lists of apps and window titles to leave out now say they apply to desktop activity.
- if you build from source, `make ci` no longer fails on a computer set to UTC, or now and then when your computer is busy. thanks @dvanduzer.
- if you build from source, `make install` now restarts the solstone app when it's running, so an update takes effect right away. before, the app kept running the old version until you restarted it or signed in again. thanks @dvanduzer.

## [2.0.25] - 2026-10-20

### Added

- you can now share desktop activity with the solstone app: which app is in front, and whether you're active or idle, or your screen is locked. all of it goes into your journal. window titles have their own switch. it all stays off until you turn it on in the window's settings tab, where you can also leave out apps and window titles.

### Fixed

- on a computer with no microphone, the solstone app no longer quits unexpectedly after a few minutes while it keeps checking for one.
- if you build from source, an update that stops on a missing development package now leaves your installed app as it was. before, it could leave the app half-updated.

## [2.0.24] - 2026-10-19

### Added

- the solstone app now has its own window. open it from your app menu for status, pause and resume, journal pairing, settings and help, even without a panel icon. opening or closing the window does not start or stop intake.
- in the window, paste a pairing link and compare your journal's mark before you confirm it. once you've paired, "open your journal" opens it in your browser.
- if you've edited config.json by hand, saving settings from the window keeps your edits, and the window tells you when a restart is needed.
- help lets you preview recent logs and save exactly what you read.

## [2.0.23] - 2026-10-18

### Fixed

- away from home, if you use the relay, the solstone app now reaches your journal through it on its first try after the connection drops. before, that first try could give up while it was still waiting on your home network, so sync showed offline for one to five more minutes.

## [2.0.22] - 2026-10-17

### Fixed

- the solstone app now takes in the session you're using, the one in front of the screen, for your journal, and moves to the new session when you switch, without a restart. before, it could stay on a session you were no longer using and miss the one you were. when none of your sessions is in front, it takes in nothing until one is.
- on X11, if the file that lets apps connect to your screen is removed while you are still logged in, the solstone app keeps taking in your session for your journal.
- on GNOME, locking your screen or logging out no longer sometimes stops the solstone app and makes it ask again to share your screen.

## [2.0.21] - 2026-10-16

### Fixed

- after you pair again, the solstone app no longer goes back over files your journal already holds; it confirms them with your journal instead.
- once browser pages have gone into your journal, the solstone extension and `solstone-linux status` no longer say they are still waiting on this computer.

## [2.0.20] - 2026-10-14

## [2.0.19] - 2026-10-12

## [2.0.18] - 2026-10-10

## [2.0.17] - 2026-10-09

### Fixed

- with journal 2.0.38 or later, the solstone app now saves your journal's current addresses each time it connects, so once it has connected after your journal's address changes, it keeps using the new one without pairing again.

## [2.0.16] - 2026-10-07

### Fixed

- after you pair again, a segment still on this computer is removed only when your journal confirms it holds that same segment. if your journal holds two segments with the same name, the solstone app now tells them apart by where each came from, and keeps the segment on this computer when it can't tell which one is its own.

## [2.0.15] - 2026-10-06

### Fixed

- a pause now lasts until you resume it, or until the time you picked runs out, even if the solstone app quits or your computer restarts. before, a restart ended the pause.

## [2.0.14] - 2026-10-05

### Fixed

- if you pair this computer with a different journal, a late refusal from the one you left no longer stops new moments from going to the journal you paired next.

## [2.0.13] - 2026-10-04

### Fixed

- after your computer wakes from sleep, new moments go into your journal at the right time and on the right day. before, they landed under a time that was off by however long the computer slept, until the solstone app restarted.
- when this computer reaches a journal it doesn't recognize and can't read your journal's mark, `solstone-linux status` now says your journal's mark is unavailable right now.

## [2.0.12] - 2026-10-03

### Added

- the panel icon's "about" menu now shows your journal's version next to the app's, with the system each runs on when it's known. "copy" puts them on your clipboard, `solstone-linux about` prints the same lines, and "report a problem" fills them in too.

## [2.0.11] - 2026-10-01

### Fixed

- this is a security fix: setup now asks you to confirm your journal's mark, and nothing waiting on this computer goes to the journal until you confirm it's your journal. before, setup finished pairing first and only printed the mark, so anything waiting could go before you had checked it, even to a journal that wasn't yours. if setup can't ask you (run from a script, say), it now needs the mark's two words, shown in your journal's network app, with --mark. if you paired before this update, you won't be asked.
- if a moment changes on its way into your journal, the changed files stay on this computer for another attempt.
- a moment that's underway when you change time zones no longer lands under a mixed-up time. each new moment takes its day and time from your computer's time zone when it starts.
- when the clocks go back an hour, intake keeps running through the repeated hour. before, it could stop.
- on some linux setups, your time zone's name was missing from each moment. the solstone app now includes it.

## [2.0.10] - 2026-09-30

### Added

- the solstone app now includes your computer's time zone with each segment that goes into your journal.

### Fixed

- an unfinished moment is kept if a new one would use the same folder.

## [2.0.9] - 2026-09-28

### Fixed

- security fix: when you paired this computer while your journal's private network was on, even over your own wifi, the solstone app sent your pairing link's one-time secret through the relay before checking it had reached your journal, so someone who could sit where the relay sits could have read the secret and used it to pair their own device. it now checks first that it's talking to your journal. please install this update before you pair again. if you paired this way, open your journal's network app and remove any device you don't recognize, including under "nothing added yet".

## [2.0.8] - 2026-09-25

### Changed

- the solstone app now removes a segment from this computer as soon as your journal confirms it has it, or that you removed it from your journal, instead of keeping it as long as your cache retention setting said (seven days unless you changed it), so that setting is gone. anything an earlier version kept goes on the first sync after this update, once your journal has confirmed it. the tray's count of today's segments is gone too.

### Fixed

- if a second copy of the solstone app started under the same login, what the first copy was in the middle of could fail to reach your journal, and the first copy then stopped. a second copy now refuses to start and notes why in its log.
- a segment the app couldn't finish is now set aside on this computer until you remove it. before, it was removed after 30 days.
- a segment you had removed from your journal is now removed from this computer too, instead of being offered to your journal again every minute.
- one segment too large to send no longer stops older segments from reaching your journal.

## [2.0.7] - 2026-09-24

### Fixed

- the solstone app no longer asks your journal every minute about what your journal already holds, and no longer rereads each file still on this computer to check it.
- a correction to the 2.0.6 notes: they said a pairing link could point at any address you can reach your journal at. a pairing link that reaches your journal directly has to use an IPv4 address, private or public. a hostname or an IPv6 address isn't accepted there.

## [2.0.6] - 2026-09-23

### Changed

- a pairing link can now point at any address you can reach your journal at, not only one on your local network. pairing over the internet works the same way as pairing at home: the link still carries your journal's fingerprint, and this computer still checks it before trusting anything.

## [2.0.5] - 2026-09-18

### Added

- `setup` now shows your journal's mark once pairing succeeds, so you can check it matches what your journal shows.

## [2.0.4] - 2026-09-16

### Added

- `solstone-linux pause` and `solstone-linux resume` work from a terminal, so pause is reachable on a desktop with no panel icon at all. `pause` on its own lasts until you resume; `pause --minutes 30` ends on its own.
- if something other than your journal answers where it's expected, you'll see it right away — with a way to compare what answered against your journal's own mark.

### Fixed

- when this computer's saved pairing stops working, sync now shows "pair again" instead of staying offline. when your journal is only unreachable, sync still shows offline while the app keeps trying.
- a picture, recording or video from your journal that stopped arriving partway could show or play as if it were complete, and stay that way for up to five minutes. it now fails to load, and opening it again fetches it again.

## [2.0.3] - 2026-09-15

### Added

- `solstone-linux panel-icon` sets up the GNOME panel icon — the tray icon, where pause and resume live. if the extension is not on your machine yet, GNOME asks you to confirm and turns it on in your current session.
- while the panel icon is missing on GNOME, the solstone app offers to set it up, once per run. "don't ask again" stops it for good.
- installing the rpm on a GNOME machine now brings the extension with it. log out and back in once, then run `solstone-linux panel-icon` to finish.

### Fixed

- `doctor` reported the GNOME panel icon extension as working when it was installed but switched off, which is the state a fresh install leaves it in. it now reports installed, switched on, and showing separately.

## [2.0.2] - 2026-09-14

### Fixed

- hand-edited settings and other config entries now stay in config.json when you use the settings command or reconnect the app.
- the tray now appears when the desktop starts after the solstone app, and returns after your desktop shell or system tray restarts.

## [2.0.1] - 2026-09-13

### Added

- "report a problem" in the tray now opens a support page with the app version, linux version, and current status filled in.

### Changed

- release install instructions now start at `updates.solstone.app`, with the package and its verification files at the same sol pbc release origin.
- the tray now uses the held-dash mark while intake is paused.

## [2.0.0] - 2026-09-10

### Added

- after pairing, your journal can receive this device's current name and app version, and the connection can pick up private network access when available.
- `status` now shows the current or last known version of your paired journal and refreshes it after each reconnection.

### Changed

- the tray now uses the solstone name, and its mark and status text show whether your journal is receiving, connecting, offline, or needs your attention.

### Fixed

- on desktops with more than one microphone, audio could come from an unused input instead of the microphone you selected. it now comes from the active microphone.
- when your journal returned an incomplete receipt, material held on this device could be cleared before every file was confirmed. it now stays until file names, sizes, and fingerprints match.
- the solstone app now stays active while desktop intake finishes. stopping it no longer hangs during desktop or audio cleanup, and reinstalling no longer starts a second copy.
- Open Journal now reaches the requested page, and media starts opening without waiting for the whole file to arrive.

## [1.0.2] - 2026-08-01

### Fixed
- the portable installer now names the sol version it installed instead of showing the Linux distribution version in its success message.

## [1.0.1] - 2026-08-01

### Changed
- pairing on Linux now starts from a pair link created in your journal. after upgrading, pair this machine again; the previous journal address and key are not carried over.
- native tar, deb, and rpm packages are now the maintained Linux releases. older PyPI versions remain available for legacy installs but do not receive new releases.

### Fixed
- on some Linux setups with USB audio, sound from the computer was missing from your journal. sol now uses the active output for system audio and keeps that sound in your journal.
- sol now reaches your journal when your home network is out of reach instead of waiting on a local connection that will never answer. if the first connection at startup does not get through, it keeps trying without needing a restart.
- a temporary refusal or an identity your journal no longer recognizes no longer leaves sol running with nothing arriving for the rest of the session. sol backs off and tries again, renewing its identity once when needed. a machine you removed from your journal stays removed.
- status now reflects the current run. it no longer carries over an earlier connection or tells an unpaired owner to wait for a connection that cannot start.

## [0.4.5] - 2026-07-13

### Fixed
- local cleanup now recognizes segments your journal has already finished processing. when your journal takes a segment in and finishes with it, it no longer keeps the original file on hand. sol used to read that as the file having gone missing, so it re-sent the segment and never released its local copy. sol now takes it as done — after confirming the file name and fingerprint still match, so nothing leaves your machine unconfirmed.

## [0.4.4] - 2026-07-04

### Fixed
- stopping or restarting sol now shuts down promptly, even with an upload mid-retry. that upload used to wait out its full retry delay first; now it ends the moment you quit sol or the machine powers off. a bad retry setting in your config no longer leaves the uploader stuck, either.

## [0.4.3] - 2026-07-03

### Changed
- the app now calls itself sol everywhere you see it — the launcher, tray, menus, status, and notifications. your journal is the memory it keeps, and solstone is the platform underneath. the command you run stays `solstone-linux`; nothing about what it does changed, only what it's called.
- segments your journal rejected or sol couldn't recover are now held for 30 days before they're removed, instead of being dropped silently. `status` and `doctor` show the count, so you can see when any are waiting.

### Fixed
- local cleanup now deletes a synced segment only after your journal confirms, file by file, that it holds everything in it. previously a segment could be cleaned up while your journal was missing part of it. if your journal can't yet confirm file by file, cleanup holds off and keeps the local copy.
- sol now recovers on its own from situations that used to leave it quietly stalled or stopped: the first screen-share dialog being dismissed, a journal that's slow to respond or offline, and speakers muted at startup (it goes on without audio and picks it back up when a device is available). an accidental second copy now declines to run rather than disturb the one already going. a round of smaller stability improvements rides along.
- closing the lid on a docked KDE laptop no longer makes sol go idle.
- chat notifications now come back on their own after a network drop, and dismissing a notification no longer counts as opening it.

## [0.4.2] - 2026-06-29

### Added
- this observer now sends your journal a small, diagnostics-only health note alongside its regular check-in, covering its name, version, how long it's been running, and whether syncing is keeping up. it carries none of what it experiences with you: no screen, audio, file paths, or titles. just enough for you to see at a glance that an observer is alive and in good health.

### Changed
- this observer now carries the sol mark across your desktop, in the app launcher and menus. the tray status icons are unchanged.

### Fixed
- installing solstone-linux now works cleanly on current debian and ubuntu. the earlier steps could fail while rebuilding the desktop graphics libraries from scratch; the updated install reuses the ones already on your system, so it goes through.

## [0.4.1] - 2026-06-17

### Added
- you can now check which version you're running. `solstone-linux --version` prints it, so when you're following along with the release notes or asking for help, you know exactly what you have.

## [0.4.0] - 2026-06-17

### Added
- a new `solstone-linux settings` command lets you adjust how this observer behaves after setup, from one place instead of hand-editing a config file. you can change how often it makes a segment, the framerate, whether it starts paused, the chat bridge, and how long it keeps local cache. setup itself stays prompt-free; your identity and pairing are left untouched.

### Changed
- this observer's settings now live under `~/.config/solstone-linux/`, where linux tools expect config to be. if you're upgrading, the move happens on its own the first time you run, with nothing to redo: no re-setup, no re-pairing. your segments stay exactly where they are.

## [0.3.3] - 2026-06-16

### Fixed
- the tray status submenu now refreshes its values every time you open it. the segment countdown, cache size, captures today, uptime, and sync line had been showing stale values on reopen on some desktops; they now reflect the current state each time you open the menu.

## [0.3.2] - 2026-06-16

### Changed
- the tray status now tells the truth about sync. it shows "connected" only when this observer has genuinely reached your journal with nothing left to send, and clearly says when it's offline, needs updating, or needs to re-authorize, instead of looking fine while quietly falling behind. the same honest status carries across the tray, `status`, and `doctor`.

### Fixed
- setup no longer asks for a journal url under any path. if you ran into a lingering "journal url" prompt during setup, that's gone — setup connects to your local journal automatically, and `solstone-linux setup --server-url <url>` still points at a journal you reach directly.

## [0.3.1] - 2026-06-15

### Changed
- chat notifications now use the journal's current callosum connection path,
  with the observer key still sent in the authorization header.

## [0.3.0] - 2026-06-14

setup is now zero-config: the observer connects to your journal automatically,
with no url to type.

### Changed
- setup no longer asks for a journal url. if your journal runs on another
  machine you reach directly, set its address with
  `solstone-linux setup --server-url <url>`.

## [0.2.0] - 2026-06-13

setup is now hands-off: the first time the observer runs, it connects itself
to your journal automatically, with no separate key step.

### Changed

- **first run sets itself up.** earlier versions asked you to create and paste
  a key to connect the observer to your journal. now the observer introduces
  itself to your journal on first run and remembers the connection on its own.
  you go straight from install to observing, with no manual key step.

## [0.1.1] - 2026-06-02

A focused maintenance release: two reliability fixes and a round of
install-instruction corrections from fresh-machine testing on Fedora,
Debian, and openSUSE.

### Fixed

- **Idle monitors no longer silently drop observations.** When a monitor
  produced no frames during a segment (a static screen with nothing
  changing on it), GStreamer still wrote a header-only WebM file. Those
  empty files were finalized, uploaded, and then failed to process in your
  journal — so that monitor's segment was lost without any signal. The
  observer now drops these empty recordings at the source and emits an
  `observe.stream_silent` event (logged at WARNING) so the gap is visible
  instead of silent.
- **Install no longer clobbers your system icon theme.** On GNOME,
  `install-service` was writing a stray `index.theme` into the shared
  hicolor icon directory, which shadowed the system index and caused
  unrelated app icons to render as the solstone diamond. The installer now
  drops only the solstone status icons (the system index already declares
  their directory) and self-heals any previously broken install on the next
  `install-service` run. A foreign or unreadable `index.theme` is left
  untouched.

### Documentation

- Corrected the Fedora and Debian system-dependency lines after fresh-box
  install testing: dropped packages that do not exist in their repos
  (`gstreamer1-plugin-pipewire` on Fedora, `gir1.2-gdk-4.0` on Debian) and
  hoisted the cairo / pycairo build toolchain onto the main install line so
  a fresh install succeeds in one shot. Added `gstreamer1.0-tools` to the
  Debian line — `gst-launch-1.0` is required for screen recording and is
  not pulled in transitively.
- Added a verified openSUSE dependency block and mirrored the corrected
  dependency lists between `README.md` and `INSTALL.md`.
- Updated the install path to lead with `pipx install solstone-linux`, then
  `solstone-linux install-service`, then `solstone-linux setup`.

### Internal

- The release script now tags the commit and cuts a GitHub release only on
  a production PyPI run; a TestPyPI run no longer leaves a tag or public
  release behind.

## [0.1.0] - 2026-05-19

First public release of solstone-linux — the Linux desktop observer
for your solstone journal.

solstone-linux runs as a systemd user service in your GNOME Wayland
session. It experiences screen and audio along with you, holds short
segments locally, and uploads them to your journal in the background.

### Install paths

- From PyPI: `pipx install --system-site-packages solstone-linux`,
  then `solstone-linux install-service` to register the systemd unit.
- From a clone: `git clone` this repo and run `make install-service`
  for development or unreleased changes.

Both paths rely on host packages for PyGObject, GStreamer with the
PipeWire plugin, PipeWire itself, `pactl`, and `xdg-desktop-portal`
with ScreenCast support. PyGObject and the GStreamer bindings ride
along from system site-packages — that is why `--system-site-packages`
matters.
