# Contributing to Mapache

## Use it

The best way to support Mapache is to use it:
[download it](https://oxcar.github.io/mapache/), map with it, and
open an issue when something goes wrong or could be better.

- **A bug**: what you did, what you expected, and what happened; the
  version (**Help → About Mapache**, or **Mapache → About Mapache** on
  macOS), your operating system, and the data if you can share it
  (a small `.osm` file, or the area and object IDs).
- **An idea**: what you want to map or do, and what gets in the way today.

If you open and issue, please test it against the release to give feedback so we can close the issue. 

## Test on Windows or Linux

Mapache is made and tried mostly on macOS, so a fix for Windows or Linux
(a graphics driver, a trackpad, a window that misbehaves) often goes out
without anyone having seen it work. If you use one of them, you can help
a lot by trying those fixes:

- Issues waiting for someone to try them are labeled
  [`windows`](https://github.com/oxcar/mapache/issues?q=is%3Aissue+is%3Aopen+label%3Awindows)
  or [`linux`](https://github.com/oxcar/mapache/issues?q=is%3Aissue+is%3Aopen+label%3Alinux).
- Each one says what to try. Download the latest version and try it on
  your computer.
- Comment on the issue with what happened, even if it all worked: the
  version, your system (Windows 11, Ubuntu 24.04 with Wayland…), and for
  graphics problems your graphics card. If something went wrong, add the
  lines of the log from the last "started" on (**Show in folder** in
  the log window, or `mapache.log` in Mapache's settings folder, as
  [Getting started](docs/guide/getting-started.md) explains).

## Translations

**You can translate Mapache, and send your translations, from the app
itself.** You don't need to download files, use other programs or make a
pull request:

1. In Mapache, open **Help → Translate Mapache…** and choose your language.
2. Write the translations. The texts on screen are listed first, and Mapache
   shows what you write at once. You can correct texts that are translated
   already, too.
3. Press **Send…**. Mapache copies your translations and opens a page of
   GitHub: paste them there and submit it. You need a GitHub account.

That's all: they will be in a later version, and you among the contributors
in the README. A few texts are as welcome as a whole language. The
[user guide](docs/guide/map.md#translating-mapache) has the details.

- Keep what is in braces as it is (`{name}`, `{n}`): Mapache fills it in.
- A "…" at the end of a command says that it asks for something before doing
  it (**Save As…**). If you leave it out, Mapache adds it.
- A text you aren't sure about can stay empty: the English one shows.
- **If your language isn't in the list**, open an issue and it will be added.
  From the next version on you can translate it in Mapache.

[Mapache's website](https://oxcar.github.io/mapache/) shows how much of each
language is translated.

### With the files

If you prefer to work with the files, the translations are in
[`crates/app/locales/`](crates/app/locales/), a `.po` file for each language
(`fr.po` is French). Edit it with [Poedit](https://poedit.net) or any text
editor: each `msgid` is the English text, its `msgstr` the translation. Then
make a pull request, or attach the file to an issue (GitHub takes it if you
add `.txt` to its name).

## Plugins

You can add to Mapache without changing its code, and without waiting for
anyone: a **plugin** brings tools, checks of the data, or lists from a website.
It can be a single JavaScript file, or be written in Rust.

- [Writing a Mapache plugin](plugins/README.md) says what one can do and where
  it shows, and explains five examples. The [reference](plugins/REFERENCE.md)
  has every field and limit.
- **It lives in your own repository**, under your name. No pull request is
  needed, and plugins aren't added to this one.
- **Plugins are experimental**, and what they can do is still being decided. If
  something you need is missing, open an issue and say what you want to make:
  that helps more than the name of a function.
- **If one closes or freezes Mapache**, or changes something it shouldn't, that
  is a bug of Mapache, not only of the plugin. Please open an issue, with the
  plugin if you can share it.

For presets, form fields, or rules about tags you don't need a plugin: write a
[pack](packs/README.md), with no code.

## Pull requests

For anything other than translations, I can't promise to review the pull
requests that come in. If you'd like to change something, open an issue
first and say what you'd like to do: we can see whether it fits the
project before you put work into it.

## Building from source

See [docs/building.md](docs/building.md).
