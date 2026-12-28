# Installing solstone-linux

These instructions are for a coding agent and human working together. The
solstone app on linux takes in what you share with it using PipeWire and
GStreamer, and all of it goes into your journal.

Your journal must already be available. If it is not, start there:
https://solstone.app/install. If your journal is on another computer, create a
pairing link for this device in your journal.

## The quick way

On x86_64 and aarch64 (64-bit ARM), the solstone installer downloads the app,
checks its signature, starts it and adds solstone to your app menu:

```bash
curl -fsSL https://solstone.app/install.sh | sh -s -- --components desktop
```

To install the app with your system's package manager instead, add
`--route package`. The installer verifies the signed release, then installs the
`.deb` with `apt` or the `.rpm` with `dnf` or `zypper`, using `sudo`:

```bash
curl -fsSL https://solstone.app/install.sh | sh -s -- --components desktop --route package
```

If you installed a standalone `.deb` or `.rpm` yourself without the package
repository, run that command once. It checks every file the package installed
against the signed release before it records the package, and changes nothing
if a file doesn't match. After that, the installer's `--upgrade` updates it.

You can also install `solstone-linux` (or `solstone` for both your journal and
the desktop app) directly from our signed `apt`, `dnf` or `zypper` repository
(OpenPGP fingerprint `BD77BD200A710D13EDF1D2555BF7582BF7EBA751`):

**Debian / Ubuntu:**
```bash
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSLo /etc/apt/keyrings/solstone-archive-keyring.gpg https://updates.solstone.app/linux/keys/solstone-archive-keyring.gpg
sudo chmod a+r /etc/apt/keyrings/solstone-archive-keyring.gpg
printf 'Types: deb\nURIs: https://updates.solstone.app/linux/apt\nSuites: release\nComponents: main\nArchitectures: %s\nSigned-By: /etc/apt/keyrings/solstone-archive-keyring.gpg\n' "$(dpkg --print-architecture)" | sudo tee /etc/apt/sources.list.d/solstone.sources >/dev/null
sudo apt update && sudo apt install solstone-linux
```

**Fedora / RHEL:**
```bash
sudo rpmkeys --import https://updates.solstone.app/linux/keys/solstone-archive-keyring.asc
printf '[solstone]\nname=solstone\nbaseurl=https://updates.solstone.app/linux/rpm/release/$basearch\nenabled=1\ngpgcheck=1\nrepo_gpgcheck=1\ngpgkey=https://updates.solstone.app/linux/keys/solstone-archive-keyring.asc\n' | sudo tee /etc/yum.repos.d/solstone.repo >/dev/null
sudo dnf install solstone-linux
```

**openSUSE:**
```bash
sudo rpm --import https://updates.solstone.app/linux/keys/solstone-archive-keyring.asc
printf '[solstone]\nname=solstone\nenabled=1\nautorefresh=1\nbaseurl=https://updates.solstone.app/linux/rpm/release/$basearch\ntype=rpm-md\ngpgcheck=1\nrepo_gpgcheck=1\npkg_gpgcheck=1\ngpgkey=https://updates.solstone.app/linux/keys/solstone-archive-keyring.asc\n' | sudo tee /etc/zypp/repos.d/solstone.repo >/dev/null
sudo zypper refresh solstone && sudo zypper install --recommends solstone-linux
```

When you install from the package repository, open the app from your app menu
and choose `start the solstone app`, or run `solstone-linux install-service`
under your own account. Your distribution's package manager (`apt upgrade`,
`dnf upgrade` or `zypper update`) updates the package from then on; run
`systemctl --user try-restart solstone-linux` after a package upgrade so the running
service switches to the new version.

Install the system dependencies below first if your desktop doesn't have them.
Then [open the window](#open-the-window). It finds a journal running on this
computer under your account and connects with one press. For a journal on
another computer, paste its pairing link. The next sections install the
portable archive by hand; Verify and Desktop notes apply either way.

when your desktop reports an active screen reader, opening a journal link takes you to the same page in your browser. the bundled window supports keyboard navigation.

## System dependencies

**Fedora:**
```
sudo dnf install gtk4 glib2 pulseaudio-libs gstreamer1 gstreamer1-plugins-base gstreamer1-plugins-good pipewire-gstreamer pipewire-pulseaudio xdg-desktop-portal xdg-utils bubblewrap xdg-dbus-proxy gstreamer1-plugins-bad-free gstreamer1-plugin-openh264 'libgtk-4.so.1()(64bit)' 'libsoup-3.0.so.0()(64bit)' 'libharfbuzz-icu.so.0()(64bit)' 'libwebpdemux.so.2()(64bit)' 'libwebpmux.so.3()(64bit)' 'libenchant-2.so.2()(64bit)' 'libhyphen.so.0()(64bit)' 'libsecret-1.so.0()(64bit)' 'libxslt.so.1()(64bit)' 'libEGL.so.1()(64bit)' 'libGLESv2.so.2()(64bit)' 'libevdev.so.2()(64bit)' 'libgudev-1.0.so.0()(64bit)' 'libgstgl-1.0.so.0()(64bit)' 'libwayland-server.so.0()(64bit)' 'libatomic.so.1()(64bit)'
```

on enterprise linux 10, omit `gstreamer1-plugin-openh264` if your repositories do not provide it. the journal window can still play WebM video. H.264 video needs a compatible GStreamer decoder.

**Debian / Ubuntu:**
```
sudo apt install libgtk-4-1 libglib2.0-bin libpulse0 libgstreamer1.0-0 gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-pipewire gstreamer1.0-x pipewire-pulse xdg-desktop-portal xdg-utils bubblewrap xdg-dbus-proxy libsoup-3.0-0 libenchant-2-2 libhyphen0 libsecret-1-0 libharfbuzz-icu0 libwebpmux3 libwebpdemux2 libxslt1.1 libevdev2 libgudev-1.0-0 libgles2 libegl1 libatomic1 libwayland-server0 gstreamer1.0-gl gstreamer1.0-plugins-bad gstreamer1.0-libav
```

**Arch:**
```
sudo pacman -S gtk4 glib2 libpulse gstreamer gst-plugins-base gst-plugins-good gst-plugin-pipewire pipewire-pulse xdg-desktop-portal xdg-utils libsoup3 libwebp libxslt harfbuzz-icu enchant hyphen libsecret libglvnd mesa bubblewrap xdg-dbus-proxy libgudev libevdev gst-plugins-bad gst-libav
```

**openSUSE:**
```
sudo zypper install libgtk-4-1 glib2-tools libpulse0 gstreamer gstreamer-plugins-base gstreamer-plugins-good gstreamer-plugin-pipewire pipewire-pulseaudio xdg-desktop-portal xdg-utils bubblewrap xdg-dbus-proxy gstreamer-plugins-bad 'libgtk-4.so.1()(64bit)' 'libsoup-3.0.so.0()(64bit)' 'libharfbuzz-icu.so.0()(64bit)' 'libwebpdemux.so.2()(64bit)' 'libwebpmux.so.3()(64bit)' 'libenchant-2.so.2()(64bit)' 'libhyphen.so.0()(64bit)' 'libsecret-1.so.0()(64bit)' 'libxslt.so.1()(64bit)' 'libEGL.so.1()(64bit)' 'libGLESv2.so.2()(64bit)' 'libevdev.so.2()(64bit)' 'libgudev-1.0.so.0()(64bit)' 'libgstgl-1.0.so.0()(64bit)' 'libwayland-server.so.0()(64bit)' 'libatomic.so.1()(64bit)'
```

**Optional HEIC / HEIF photo import:** converting HEIC and HEIF photos on import uses your system's `gdk-pixbuf` HEIF loader and an HEVC decoder. If your distribution does not include both by default:
- **Debian / Ubuntu:** `sudo apt install heif-gdk-pixbuf libheif-plugin-libde265` (omit `libheif-plugin-libde265` on Debian 12 or Ubuntu 22.04, where `libheif1` includes it)
- **Fedora:** install `libheif-freeworld` from RPM Fusion Free (alongside `libheif` and `glycin-loaders` or `heif-pixbuf-loader`)
- **openSUSE:** install `gdk-pixbuf-loader-libheif` and an HEVC-capable `libheif` / FFmpeg codec package (such as from Packman)
- **Arch:** `sudo pacman -S libheif` (which pulls `libde265` for HEVC)

Without both, the app says this device can't convert the photo and leaves HEIC and HEIF photos out of your journal.

## Install a release

Releases are published to `updates.solstone.app`. Read
`https://updates.solstone.app/solstone-linux/release/latest` for the current
version:

```bash
curl -fsS https://updates.solstone.app/solstone-linux/release/latest
```

It prints one line, `version=<VERSION>`. Read it into a variable that the
commands below use, so you don't type the version by hand:

```bash
SOLSTONE_VERSION=$(curl -fsS https://updates.solstone.app/solstone-linux/release/latest | sed -n 's/^version=//p')
echo "installing solstone-linux $SOLSTONE_VERSION"
```

Run the rest of these steps in the same shell. In a new one, set
`SOLSTONE_VERSION` again first.

Download paths use the bare version, `release/<VERSION>/` with no `v`, even
though the GitHub tag is `v<VERSION>`. There is no directory listing, so fetch
each file by name. For any version the files are, on x86_64:

- `solstone-linux_<VERSION>-1_amd64.deb`
- `solstone-linux-<VERSION>-1.x86_64.rpm`
- `solstone-linux-<VERSION>-linux-x86_64.tar.gz`
- `solstone-linux-<VERSION>-linux-x86_64.rust-release-manifest.json`
- `solstone-linux-<VERSION>-linux-x86_64.rust-release-manifest.json.minisig`
- `SHA256SUMS`

and on aarch64 (64-bit ARM), from 2.0.26:

- `solstone-linux_<VERSION>-1_arm64.deb`
- `solstone-linux-<VERSION>-1.aarch64.rpm`
- `solstone-linux-<VERSION>-linux-aarch64.tar.gz`
- `solstone-linux-<VERSION>-linux-aarch64.rust-release-manifest.json`
- `solstone-linux-<VERSION>-linux-aarch64.rust-release-manifest.json.minisig`
- `SHA256SUMS-aarch64`

`uname -m` prints which one your computer is. The commands below use the x86_64
names; on aarch64, use the aarch64 names above in their place.

**Verify first.** Download the package you will install, the release manifest,
and its adjacent `.minisig` file:

```bash
base="https://updates.solstone.app/solstone-linux/release/$SOLSTONE_VERSION"
curl -fLO "$base/<the-package-you-will-install>"
curl -fLO "$base/solstone-linux-$SOLSTONE_VERSION-linux-x86_64.rust-release-manifest.json"
curl -fLO "$base/solstone-linux-$SOLSTONE_VERSION-linux-x86_64.rust-release-manifest.json.minisig"
```

Then fetch the published key, authenticate the manifest, and check the package
against the digest in that manifest:

```bash
curl -fLo solstone-linux-release.pub https://updates.solstone.app/solstone-linux/minisign.pub
minisign -Vm "solstone-linux-$SOLSTONE_VERSION-linux-x86_64.rust-release-manifest.json" -p solstone-linux-release.pub
jq -r --arg package "<downloaded-package>" \
  '.artifacts[] | select(.path == $package) | "\(.sha256)  \(.path)"' \
  "solstone-linux-$SOLSTONE_VERSION-linux-x86_64.rust-release-manifest.json" \
  | sha256sum -c -
```

Minisign authenticates the release manifest. The next command checks the
downloaded file against the authenticated SHA-256 digest. Replace
`<downloaded-package>` with its exact filename, such as
`solstone-linux-${SOLSTONE_VERSION}-linux-x86_64.tar.gz`. You run these checks;
`scripts/install.sh` does not. If either command refuses the files, stop.

For a `.deb` or `.rpm`, use the installer's [package route](#the-quick-way),
which checks the package for you.

For the portable archive, `scripts/install.sh` does not check our minisign
signature. Complete the verify-first step above before running it. The
installer is in the matching release source checkout, not inside the archive:

```bash
scripts/install.sh "solstone-linux-$SOLSTONE_VERSION-linux-x86_64.tar.gz"
```

if your standalone portable app already opens the journal in its own window,
`scripts/install.sh --journal-window-only <verified-tarball>` updates that window.
use the same prefix as the original install. close and reopen the journal window
to use the new engine. for a browser-only release, update the full app first.

The archive includes `INSTALL-NOTES`, which is the canonical cross-distribution
runtime dependency list, and `RUST_DEPENDENCY_NOTICES.txt`, reproducing third-party crate license texts. Native packages install the app under the system prefix.

### Update a release

from installer revision 37, a new copy of the solstone app installed on its own in your home folder checks once a day and installs available updates automatically. you can use a journal on another computer. to leave updates off, add `--no-auto-update` or `--no-start` when you install.

run `solstone-linux update --automatic status` to see whether automatic updates are on. use `on` or `off` in place of `status` to change it. if you installed just the app in your home folder with an earlier installer revision, run the installer once with `--components desktop --upgrade` before turning updates on.

if you installed with `--no-path`, use `~/.local/bin/solstone-linux` in place of `solstone-linux`. with a custom `--prefix`, use `bin/solstone-linux` under that folder. if the installer couldn't turn on updates or the app paused them after two failed attempts, run `solstone-linux update --automatic on` to resume daily checks. the app checks the signature before installing an update.

With automatic updates on, the app updates along with your journal when the
solstone installer set up both for your account on this computer, in either
order, and neither with `--route package`. From journal 2.0.82, your journal
checks once a day: a running app that changed restarts on the new version, and an
app you quit stays quit.
`solstone update --automatic status` shows whether it's on.

to update by hand, run the installer again with `--upgrade`. If the app is running, it restarts on the new version. From
version 2.0.45, an app you quit stays quit:

```bash
curl -fsSL https://solstone.app/install.sh | sh -s -- --components desktop --upgrade
```

That works for the package route too. To update the portable archive by
hand, verify and install the newer archive as above, then run:

```bash
solstone-linux install-service
```

Installing by hand replaces the app on disk but doesn't restart it, so the
solstone app keeps running the old version until this step. It rewrites the
service files for the new version and restarts the app if it's running. From
version 2.0.45, an app you quit stays quit. If the window is open, close it and
open it again.

### Open the window

open solstone from your app menu or the panel icon. the current window opens on `home`,
where you can see your sources and status. the sidebar also has `your journal`,
`this computer`, `updates` and `help`. in a narrow window, use the menu button
at the upper left to open the sidebar.

if `home` shows `start the solstone app`, choose it when you're ready. this
starts the app now, and when you log in to this computer unless `start at login`
is off. opening or closing the window does not start or stop intake. if your
version has an older layout or no window, you can
[pair from a terminal](#pair-from-a-terminal).

in `your journal`, the window says when it has found your journal running on this
computer under your account. choose `connect to your journal` to let the app
verify the mark for you. pairing starts when you press it. a journal under
another account is never offered.

For a journal on another computer, paste its pairing link, or open the link and
choose `open in the solstone app`, which fills it in here and waits for you. Either
way, compare the displayed mark with your journal's mark before confirming it. You
can pair again while intake continues.

The solstone installer and the packages register the `solstone:` link handler when
the desktop's `update-desktop-database` is installed. If you used the quick way and
a clicked link goes nowhere, [update](#update-a-release). If it still goes nowhere,
paste it.

`start at login` in `this computer` is on until you turn it off. with it off, the
app doesn't start when you log in, and while it isn't running it takes nothing in,
terminal included. choosing `start the solstone app`, turning on screen, audio or
terminal, or opening `your journal` still starts it. changing `start at login`
doesn't start or stop the app, and updates keep your choice. you can also
[change it from a terminal](#start-at-login-from-a-terminal).

while the solstone app is running, you can choose whether to show the cursor and
whether to start paused in `this computer`. these changes apply the next time
the app starts. the page also shows the segment duration and the path to your
config file, normally `~/.config/solstone-linux/config.json`.

In `help`, read recent logs before choosing `save a copy…`. The saved file is
exactly the preview you read. Saving does not send it anywhere.

The window requires GTK 4.6 or newer. Debian and RPM recommend it, and the
portable archive needs it installed separately. The intake process has no GTK
dependency and keeps running when the window closes or cannot start. A computer
with no desktop can run the app without GTK, for terminal.

if glow, tiles or the journal window can't open, run `solstone-linux doctor`. it checks the journal window separately from glow and tiles. if a library is missing, it names the library and gives you an install command when it knows which package to use.

on some ubuntu and linux mint systems, the app needs permission to keep web content separate from the rest of the app. if you installed the signed app in your home folder, open "your journal" in the solstone app and choose "check status". if you see "set up windows", open it and choose "ask for approval". linux asks an administrator to approve dpkg installing a system service for these windows. setup lets these windows open under your linux login. the app stays in your home folder and ordinary updates need no approval.

you can choose "not now" and come back here later. you can still open your journal in your browser. after the checks pass, choose "open your journal" or try glow or your tile again. if the checks fail, visit [support.solstone.app](https://support.solstone.app).

an administrator can run `sudo dpkg --remove solstone-window-service` to remove the service. this closes the windows that use it for everyone on this computer. it leaves each person's app and journal in place.

### Pair from a terminal

Save the pairing link as `pairing-link.txt`. The service command writes the
systemd user unit and starts the solstone app the first time. It also enables the
unit and writes the desktop autostart entry, so the app starts when you log in,
unless you've turned [start at login](#start-at-login-from-a-terminal) off. From
version 2.0.45, it leaves an app you quit stopped:

```bash
solstone-linux install-service
systemctl --user stop solstone-linux
solstone-linux setup < pairing-link.txt
systemctl --user start solstone-linux
```

From a terminal, a pairing link is the only setup path:

```bash
solstone-linux setup < pairing-link.txt
```

```bash
solstone-linux setup --mark "word word" < pairing-link.txt
```

The pairing link comes from your journal. A journal on the same machine uses the
same private network path as any other journal. There is no URL, key, local installation
of the journal or Python, or direct fallback to configure. The solstone app can
continue taking in what you share while unpaired or offline. Setup asks you to confirm your journal's mark, or takes `--mark` when there is no terminal. Nothing goes into your journal until you confirm. `solstone-linux confirm` confirms a mark while the solstone app is running. Setup still needs the app stopped, because setup takes the private-state lock.

### Start at login from a terminal

This works with or without a desktop:

```bash
solstone-linux start-at-login off
```

`on` turns it back on. On its own, `solstone-linux start-at-login` says whether the
app starts at your next login.
Changing it doesn't start or stop the app. Your choice holds through updates,
`solstone-linux install-service`, and removing and reinstalling the app. With it
off, start the app when you want it with `systemctl --user start solstone-linux`.

On a computer with a desktop, `systemctl --user disable solstone-linux` alone
doesn't turn it off, because your desktop still starts the app from its autostart
entry. On any computer, `solstone-linux install-service` enables the service again.

### After you log out

On a computer with no desktop, the first `solstone-linux install-service` also sets
the app to keep running after you log out and to start when the computer does. For
that it turns on lingering for your account, which keeps your other background
services running too, and tells you it did. `loginctl disable-linger` turns it off.
`install-service` doesn't do this if you've turned start at login off, or if your
home folder is encrypted and opens when you log in.

If the system doesn't let your account turn lingering on, if the app was already
installed, or if your own home folder is a separate mount (a separate `/home` doesn't count),
`install-service` prints the command that does it:
`sudo loginctl enable-linger $USER`.

On a computer with a desktop, the app starts when you log in. If your journal is on
the same computer and was set up to keep running, the app does too.

## Build from source

a source install of the Rust binaries uses your browser unless you also install the matching bundled journal window. the signed desktop packages include it.

Install rustup, a C toolchain, CMake, pkg-config, GTK4/GLib/GStreamer development headers (GTK4's are `gtk4-devel` on Fedora and `libgtk-4-dev` on Debian and Ubuntu), PulseAudio development headers, and the `minisign` and `shellcheck` commands, which `make ci` runs. Then:

```bash
git clone https://github.com/solpbc/solstone-linux.git
cd solstone-linux
make bootstrap
make ci
make install
solstone-linux window
```

`rust-toolchain.toml` selects the exact compiler, components, and target. `make
install` explicitly establishes them and cargo-deny before installing the app.

A source install does not add solstone to your app menu. Open the window with
`solstone-linux window`.

## Update from source

```bash
git pull
make agent-setup
make ci
make install
solstone-linux window
```

`make agent-setup` downloads any crates the new version added, which `make ci`
needs because it runs offline. A new version can also need a new development
package; if the build stops on a missing system library, install the headers
listed under Build from source. `make install` builds both binaries before it
installs either, so a failed build leaves the installed app unchanged. If the
solstone app is running, `make install` restarts it on the new version. If the
window is open, close it and open it again.

Setup and runtime deliberately share one private-state lock. Confirm changes pairing state while the solstone app is running, and setup still needs the app stopped because it takes the lock. If the solstone app is running, setup exits before consuming any input and leaves intake state, configuration, and private state unchanged.

## Verify

```bash
systemctl --user status solstone-linux
solstone-linux status
```

## Desktop notes

on a new installation, screen and audio start off. turn them on separately on home. when you turn on screen, desktop activity starts with it unless you've turned activity off.

on Wayland, your desktop can ask which screens to share. declining leaves desktop activity and audio as you set them. turn off screen to stop desktop activity too. turn off audio to stop the microphone and computer sound.

Activity detection uses screen-lock and power-save signals to notice when you step away. GNOME provides both signals; KDE Wayland provides screen lock; X11 can also provide DPMS power save. Where neither signal is available, the solstone app on linux still takes in what you share and that material goes into your journal, but activity-based segment boundaries do not trigger.

### Your tmux sessions

the app can take in your tmux sessions, and all of it goes into your journal.
it's off until you turn it on with the `terminal` switch on `home` or with
`solstone-linux terminal on`, and it needs tmux on this computer. it uses this
app's connection to your journal. terminal follows your account rather than the
desktop in front of the screen, so it works over SSH and on a computer with no
desktop. pausing the app pauses it too. `solstone-linux terminal status` shows
what it's doing.

if solstone for tmux is on this computer, use `solstone-linux terminal on` in a
terminal. it asks before moving your tmux intake into the solstone app.
what's waiting goes into the journal paired with the solstone app. if the app
isn't paired yet, it can use the existing pairing from solstone for tmux.
anything that can't go stays on this computer. solstone for tmux stops for good.
`solstone-linux terminal adopt-tmux` makes the same move and turns terminal on
only if solstone for tmux was on.

A session is taken in, and goes into your journal, while someone types in it, or attaches
or detaches. To also take in a session's output in its current window when nobody is
typing, such as an agent working on its own, name it in `output_sessions` inside
`terminal_settings` in `~/.config/solstone-linux/config.json`, then run
`systemctl --user restart solstone-linux`. A `*` matches any run of characters. Keep the rest of the
file as it is:

```json
{
  "terminal_settings": {
    "output_sessions": ["agent-*", "build"]
  }
}
```

Terminal settings are read only inside `terminal_settings`. `output_sessions` left at the
top of the file is not used, and `solstone-linux terminal status` lists it as an ignored setting.

`solstone-linux desktop-capture off` turns off screen, audio and desktop activity, and the
window has separate switches for screen and audio.

### Which desktop session it takes in

The solstone app takes in only your own desktop session, and only while it is the one in
front of the screen. What it takes in goes into your journal. It asks the computer's login
manager which session is in front, as it runs, so when you switch sessions it follows you
without a restart.

When your session is not the one in front of the screen, the solstone app takes in
nothing, neither screen nor sound, until it is again. That covers someone else's session,
the login screen, and the time after you log out. A separate session you log in to from
another computer, such as a remote login, is never taken in. Sharing the desktop that's in
front of the screen doesn't stop intake.

When your screen is locked, the solstone app stops taking in the screen, but not sound,
until you unlock it. That needs a desktop that reports the lock. On some, such as LXQt,
the app can't tell, so locking alone doesn't keep your screen out of your journal.

If the panel icon says "can't reach your desktop", your session is in front but the
solstone app can't connect to it. Log out and back in to fix that. `solstone-linux doctor` shows which session it is following.

### The panel icon

The panel icon is the tray icon on KDE and an icon in the top panel on GNOME. It is
one way to reach pause and resume. It uses the StatusNotifierItem D-Bus protocol: KDE supports
that directly, GNOME does not, and GNOME needs the AppIndicator extension before an icon
can appear at all.

On GNOME, run:

```bash
solstone-linux panel-icon
```

What happens next depends on whether the extension is already on your machine.

If it is not, GNOME asks you to confirm, then installs the AppIndicator extension from
extensions.gnome.org and turns it on in your current session. There is no logout. The
solstone app picks up the panel icon within a few seconds.

If you installed the rpm, the extension came with it and is already on disk, but GNOME has
not loaded it yet. Log out and back in once, then run the command again to turn it on.

Either way, `solstone-linux doctor` reports what it found.

If the command cannot reach extensions.gnome.org, or your desktop does not allow
extensions to be installed, install your distribution's package instead, then log out and
back in, then run the command again:

```bash
sudo dnf install gnome-shell-extension-appindicator   # Fedora
# log out and back in
solstone-linux panel-icon
```

While the panel icon is missing, the solstone app offers to set it up once per run.
"don't ask again" writes `"panel_icon_offer": false` into
`~/.config/solstone-linux/config.json`. Set it back to `true` there and restart the app
to see the offer again.

Without a panel icon the solstone app keeps working normally, and everything you share
with it still reaches your journal. Use a terminal:

```bash
solstone-linux pause               # until you resume
solstone-linux pause --minutes 30  # ends on its own
solstone-linux resume
```

These are the same controls the panel icon menu uses, so they work whether or not a panel
icon is there. They also work over SSH, as long as you are signed in as the same user.

## Historical note: version 0.4.5

Version 0.4.5 was the final pre-native Python release. Current installation uses
the native Debian, RPM, or portable package described above.
