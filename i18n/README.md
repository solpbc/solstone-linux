# Linux string catalog

The desktop window, panel menu, command-line app and terminal helper share
the catalog in `catalog/`. The compiler emits Rust resources for the app
and supplies the strings used to generate desktop and package metadata.
Production includes `en-US`, `de`, `es-419`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `mr`, `my`, `pt-BR`, `te`, `th`, `vi` and `zh-Hans`.

Each process resolves its message locale once. The window resolves it at startup.
`LC_ALL`, `LC_MESSAGES` and `LANG` determine the base locale, in that order.
`LANGUAGE` supplies a colon-separated preference list for locales other than
`C` and `POSIX`. Fluent tries the listed languages, then the base locale, then `en-US`. The terminal helper inherits its
parent's environment. The service uses the systemd user manager's
environment. The graphical autostart entry imports the session's locale
variables into that manager before it asks systemd to start the service. With
start at login off there is no such entry, so the window imports the same
variables when it starts the service.

GTK reads the session locale for its own widgets and dialogs. The window
sets its layout direction from the app's selected language before building
its widgets. The window's number formatter uses the session's regional
settings. Dates come from the catalog, so their order and month names follow the
app's language. The source summary keeps its existing English number grouping.

Desktop launchers and KWin metadata gain locale-qualified keys when
additional locales are enabled.
GNOME Shell extension metadata and package descriptions have a single
source-language value. The user service's description is rendered when
the unit is written. Command names, flags, input tokens, journal mark
words, wire fields and diagnostic logs are stable values. Clap, systemd
and the desktop environment supply their own messages.

## Editing and regenerating

Edit the source Fluent file and its message sidecar. Use a whole sentence
with named arguments when the app supplies a value. See the [compiler
documentation](https://github.com/solpbc/solstone-journal/tree/main/tools/i18n)
for source locks, sidecar revisions, history and retirement.

Build the compiler revision recorded in `compiler.json` with its locked
dependencies. Regenerate the outputs and run the drift check:

```sh
I18N_COMPILER=/path/to/i18n-catalog python3 scripts/i18n.py
make check-i18n
```

`make ci` runs the same drift check offline. Commit catalog changes with
the regenerated files. Adding a language requires an approved translation,
registry membership, an updated compiler pin and regenerated resources.

## Draft locales

Any future draft locale registered in the pinned locale registry (`tier: "draft"`; `development` released, `production` withheld) keeps its draft translations in `catalog/translations/<locale>.ftl` (or sharded files under `catalog/translations/<locale>/`), and production builds exclude it. The fifteen translated locales (`de`, `es-419`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `mr`, `my`, `pt-BR`, `te`, `th`, `vi` and `zh-Hans`) are released in production alongside `en-US`. Unapproved legal and statutory messages stay absent from translation files for draft and ordinary release locales and fall back to English in development and production builds. When editing English prose, run `i18n-catalog lock i18n/catalog` to refresh `source-lock.json`, copy each changed `source` hash into its sidecar `source_revision`, and do not pass `--acknowledge <locale>` for any locale whose translation you have not updated: leaving prior acknowledgments untouched marks edited entries stale until a translator updates them.
