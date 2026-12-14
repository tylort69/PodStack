<div align="center">

<img src="assets/icon.png" width="112" alt="PodStack icon">

# PodStack

**The EVE Online companion for capsuleers who fly more than one character.**

Skills, wallets, kills, markets, industry, planets, contracts and doctrines for every character you own, in one fast
native desktop app.

[![License: AGPL v3](https://img.shields.io/badge/license-AGPL--3.0-blue.svg)](LICENSE.md)
[![Platform: Linux | Windows](https://img.shields.io/badge/platform-Linux%20%7C%20Windows-informational.svg)](#install)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust%20%2B%20GTK4-orange.svg)](#building-from-source)
[![Release](https://img.shields.io/github/v/release/tylort69/PodStack?label=release)](https://github.com/tylort69/PodStack/releases)

[Features](#features) · [Screenshots](#screenshots) · [Install](#install) · [Getting started](#getting-started) ·
[Privacy](#your-data-and-privacy) · [Building](#building-from-source) · [FAQ](#faq)

<img src="docs/screenshots/overview.png" width="100%" alt="The PodStack overview with six characters">

</div>

---

## Why PodStack

EVE rewards running several characters at once: a main, a hauler, a capital alt, a few skill farms. The game client
shows one at a time. PodStack shows them all, side by side, and does the arithmetic EVE players otherwise do in
spreadsheets: what each character can fly, what a doctrine still needs, what an industry job really costs at
today's cost index, what a buyback should pay, what your planets earn per hour, and what you spent on alliance
contracts over the last six months.

- **Built for many characters.** Every page works across all your characters at once, with per-character and
  combined totals. Thirty characters are as comfortable as one.
- **Native and fast.** Written in Rust with GTK4, PodStack starts quickly, stays light on memory, and never waits
  on the network to draw a page.
- **Always current game data.** Ships, blueprints, reactions, PI schematics, structure bonuses, the map and its
  stargates come from CCP's official static data export, and PodStack downloads each new release by itself. A
  balance patch never needs a PodStack update.
- **Yours, locally.** Your tokens and data never leave your computer except to talk to CCP's own servers.
- **Beautiful on your desktop.** A Material You (Material 3) design that takes its colors from your wallpaper, an
  EVE faction, or any color you choose.

## Features

### Characters and skills

- **Overview** of every character: Alpha/Omega, corporation and alliance, wallet, skill points, the skill in
  training and time left.
- **Your own order in the sidebar.** Drag characters to reorder them, and sort them into folders and subfolders
  (by account, by corporation, by role: fleet, capitals, industry, scouts…), collapsed or open as you like. "Group
  by account" and "Group by corporation" fill the folders for you to start from.
- **Character pages** with summary, skills, skill plans, clones and implants, mail, wallet (journal, transactions
  and balance chart), market orders, contracts, assets, industry, research agents, planets, notifications,
  calendar, standings, contacts, kill log, medals and ESI scope health.
- **Skill plans** with remaps, implants, accelerators and skillbook costs; import and export (PodStack JSON,
  EVE's skill plan text, EVEMon); a fit planner that turns any fit into a plan.
- **Skill browser** and **ship browser** with training times for any of your characters.
- **Queue health** across every account: idle queues, paused training, failing logins and ready injectors at a
  glance.
- **SP farming**: farms, injectors ready, time to the next one, and ISK per farm per month after fees, extractors
  and Omega or MCT costs.

### Wallet

- **Every wallet together**: combined balance, income, spending and net for the last 7, 30 or 90 days or all of
  it, per day on a chart.
- **Where the ISK comes from**: ratting (bounties and ESS), missions, market sales split into ore and minerals,
  planetary materials and other goods, contracts, skill injectors, insurance and more.
- **Where it goes**: market purchases, taxes and broker fees, industry jobs, PLEX, skills and clones, and the
  rest.
- **Top earning activities** after each activity's own costs, so you can see whether ratting, mining, trading or
  SP farming actually pays, and a per-character table of who earns what and how. Every category opens the journal
  entries behind it.

<img src="docs/screenshots/wallet.png" width="100%" alt="The wallet across all characters, with income by source">

### Kills and losses

What a killboard shows one character at a time, for all of your characters together.

- **Totals** for the last 7, 30 or 90 days or everything PodStack has seen: kills and losses, ISK destroyed and
  lost, ISK efficiency, solo kills, final blows, and kills several of your characters were on, which count once.
- **Over time**, **per character**, **per ship you flew**, and by the victims' ship class or group.
- **Where and who**: systems, regions and security bands, the corporations and alliances you kill most and that
  kill you most, and the hours and weekdays you fight.
- **Top kills and most expensive losses**, and every killmail with its fit, what dropped, the attackers (your characters
  marked) and a link to zKillboard.
- **Every kill you were on.** ESI only gives a character its losses and the kills where it landed the final blow,
  so PodStack also reads your characters' killmails from [zKillboard](https://zkillboard.com), which has the kills
  you only took part in and your history from before PodStack. You can turn that off on the page.
- **History that keeps growing.** ESI only lists recent killmails; PodStack keeps every one it sees.

<img src="docs/screenshots/kills.png" width="100%" alt="Kills and losses across all characters">

### Doctrines

For alliance pilots juggling several fleets and several characters.

- **Groups, SIGs and doctrines.** Make a group for each alliance or community you fly with, subgroups for its SIGs
  (Capitals, Incursions, Blobs…) as deep as you like, and doctrines under any of them. Nesting is there when you
  want it, never required.
- **Fits in, fits out.** Paste fits from EVE's fitting window, Pyfa or any EFT text (several at once), EVE's XML
  export or DNA links. Copy any fit or a whole doctrine back as EFT, and share a group or your whole library with
  corp mates as one file.
- **Doctrines from in-game fittings.** On request, read a character's saved fittings (or an export file) and make a
  doctrine of each set whose names belong together, in a new group under Auto-generated, leaving your own as they
  are. EVE doesn't let apps read corporation or alliance fittings, so save those to a character first.
- **Who can fly what.** For every doctrine, which of your characters can fly each fit, which can only sit in the
  hull, and how long until the rest can.
- **Skill plans in one click.** For any character and any fit (or a whole doctrine), copy the missing skills in
  EVE's own skill plan format, or add them to a PodStack skill plan.
- **Pilots** shows every character's flyable doctrine fits, and a characters × doctrines matrix.
- **Ships** counts your pilots per hull class ("4 dreadnought pilots, 17 battleship pilots") and drills into races
  and individual hulls, with the training time for everyone else.
- **Stock** shows each pilot's stock of the doctrine ships it can fly: how many of each fit it has, fitted or as
  hulls, and where they are, against a **stock target** you set overall, per doctrine and per fit, for everyone or
  for one pilot. A doctrine can also name **places** its ships must be (stations, structures or whole systems, such
  as a SIG's staging): then the target applies at each place and only ships there count. Places are found by name,
  including private structures your characters can dock at, with no assets needed there. A **shopping list** for
  each character, or for the characters you pick, says where to take the rest and prices it at Jita when you ask
  (**Get Jita prices**: pricing takes an ESI request per item type); copy it into the game's Multibuy (in parts of
  100 items, as many as Multibuy takes) or save it as a CSV file.

<img src="docs/screenshots/doctrines.png" width="100%" alt="A doctrine with its fits and who can fly each">

### Contracts

From the occasional ship purchase to running a buyback or courier service.

- **History beyond 30 days.** ESI only lists a month of contracts; PodStack keeps every contract it sees, so "how
  much did I spend on alliance ship contracts in the last six months" has an answer.
- **Spending and income** per character and across all of them: bought, sold, hauled and shipped, by
  counterparty, by item, by availability (alliance, corporation, personal, public), by tag, over time.
- **Every contract** with filters, tags, notes and CSV export, and a detail view with the items' market value, the
  courier route and its security, and auction bids.
- **Courier**: active hauls with deadlines and collateral at risk, hauling history (ISK per jump, per m³, failure
  rate, top routes), a quote calculator for your own rate cards, and a finder for public couriers by distance,
  volume, collateral and ISK per jump.
- **Buyback**: programs with rates per item group, paste-and-appraise offers with the contract to create, an
  incoming queue that flags over-asking contracts at live prices, and the buyback's margin over time.
- **Deals**: public item exchanges and auctions in any region, ranked by discount to market.
- **Corporation contracts** too, for corporations that run the service.

### Market

- **Browser** for any item's order book and price history in any region or trade hub.
- **Orders** across all characters, with where each stands against the competition.
- **Profits**: trade profits matched from transactions, a warehouse of what's still unsold, and margins after
  broker fees and sales tax at your skills and standings.
- **Tools**: a margin calculator and an appraisal for any pasted list, hangar or fit.

### Industry

From a first frigate to alliance capital programs.

- **Jobs** and free slots across all characters.
- **Blueprints** you own, and every blueprint in the game.
- **Calculator**: materials, time and job cost for any manufacturing, reaction, invention or research job, with
  the system's cost index, structure and rig bonuses, facility tax and decryptors.
- **Planner**: build anything (a shopping list, a fit, a fleet of titans) from the ground up: every component
  that has a blueprint and every reaction under it, down to raw materials. Each job is costed the way the game
  does it (materials rounded per job, estimated item value, the system cost index, facility tax and the SCC
  surcharge), with a build tree, a table of every job, a shopping list, and a build time scheduled across the job
  slots of the characters you pick.
- **Facilities** with your structures and rigs, and **Systems** to find the cheapest place to build.

<img src="docs/screenshots/industry.png" width="100%" alt="The industry calculator">

### Planetary industry

- **Colonies**: every planet's extraction, factories, storage fill and value per hour, with expiring and stalled
  colonies flagged.
- **Maintenance**: everything to do this week across all characters, most urgent first.
- **Chains**: every commodity from planet to P4, and a calculator for any product and amount.
- **Profit** per factory hour after customs tax, a **finder** for systems by planet type, and **plans** that lay
  out a production chain across your characters.

### Everything else

- **Assets** per character, as a flat list or with **ships as containers**: fitted modules, drones and cargo sit
  under their ship, and the ship's value includes everything in it.
- **Asset search** across all characters, with estimated values.
- **Alerts on your desktop and on Discord**: training stopped or running low, lapsed to Alpha, injector ready,
  contract completed or assigned to you, courier due soon, new mail, jump fatigue ended, industry job ready, PI
  extractor stopped, market order finished, new notifications, calendar events, a login that stopped working, and
  new permissions an update needs. Send each one to desktop
  notifications, to Discord (a channel webhook, or your own bot in a channel or by direct message), to both or to
  neither, per alert type and per character.
- **Tray icon** with close-to-tray, and alerts that keep running while the window is hidden.
- **Password-protected backup and restore** of your logins, characters, plans and settings in one file.

## Screenshots

| | |
|:---:|:---:|
| <img src="docs/screenshots/character.png" alt="A character's summary"> | <img src="docs/screenshots/contracts.png" alt="Contract spending and income"> |
| A character's summary | Contracts: spending and income |
| <img src="docs/screenshots/pilots.png" alt="Pilots by doctrine"> | <img src="docs/screenshots/ships.png" alt="Pilots per hull class"> |
| Doctrines: pilots × doctrines | Doctrines: pilots per hull class |
| <img src="docs/screenshots/courier.png" alt="Courier history"> | <img src="docs/screenshots/pi.png" alt="Planetary industry chains"> |
| Contracts: courier history | Planetary industry: production chains |
| <img src="docs/screenshots/market.png" alt="The market browser"> | <img src="docs/screenshots/industry.png" alt="The industry calculator"> |
| Market browser | Industry: a Tech II build with invention |
| <img src="docs/screenshots/planner.png" alt="The industry planner building a titan"> | <img src="docs/screenshots/doctrine-ships.png" alt="Doctrine ship stock and what's short"> |
| Industry planner: a titan from the ground up | Doctrines: each pilot's stock of doctrine ships |
| <img src="docs/screenshots/assets.png" alt="Assets with ships as containers"> | <img src="docs/screenshots/wallet.png" alt="The wallet across all characters"> |
| Assets: ships as containers | Wallet: income and spending across characters |
| <img src="docs/screenshots/kills.png" alt="Kills and losses across all characters"> | <img src="docs/screenshots/overview.png" alt="The overview with characters in folders"> |
| Kills and losses across all characters | Characters in folders in the sidebar |

## Install

### Arch Linux

Download the package from the [latest release](https://github.com/tylort69/PodStack/releases) and install it:

```sh
sudo pacman -U podstack-git-*.pkg.tar.zst
```

Or build the package yourself from the PKGBUILD in this repository:

```sh
git clone https://github.com/tylort69/PodStack.git
cd PodStack/packaging/arch
makepkg -si
```

Optional extras: `matugen` (colors from your wallpaper), a notification daemon such as mako, dunst or swaync
(desktop alerts), and a bar with a tray such as waybar (tray icon). Hyprland users can add the window rules in
[`packaging/hyprland/podstack.lua`](packaging/hyprland/podstack.lua).

### Windows

Download **PodStack-Native-Setup-x.y.z.exe** from the [latest release](https://github.com/tylort69/PodStack/releases)
and run it. It installs for your user only (no administrator prompt) into `%LOCALAPPDATA%\Programs\PodStack Native`,
adds PodStack to the Start menu and can be removed from **Settings → Apps** like any other app. Installing a newer
version over it keeps your characters and settings.

An installed PodStack updates itself: when a new version is out, the button in the top bar offers **Update and
restart**. PodStack then downloads the new installer, checks it against the release's SHA-256 file, closes, installs
it and opens again. With **Install updates automatically** (Settings → General → Updates) it downloads new versions
by itself and installs them the next time you quit PodStack.

The installer isn't code-signed yet, so Windows SmartScreen may say it "protected your PC". Choose **More info →
Run anyway** to continue.

Prefer not to install? The **portable zip** runs from any folder: unzip it and start `bin\podstack.exe`. Windows
only shows notifications for installed apps, so desktop alerts need the installer (Discord alerts work either way),
and the portable copy doesn't update itself: its top bar button links the new release instead.

PodStack Native keeps its files apart from the original Electron PodStack, so you can have both installed.

### Other Linux distributions

PodStack runs anywhere GTK 4.20 or newer does. [Build it from source](#building-from-source) and run the binary,
or install the desktop entry in [`packaging/`](packaging) alongside it.

## Getting started

1. Open PodStack and choose **Add character**.
2. Log in with EVE Online in your browser and approve the permissions PodStack asks for. The browser then shows
   "Logged in" and PodStack adds the character by itself. (If something else on your computer uses the port
   PodStack listens on, the browser shows an error page instead: copy its address and paste it into PodStack.)
3. Repeat for each of your characters. PodStack starts loading their data at once and keeps it fresh in the
   background.

**Use your own EVE application** if you prefer: register it at
[developers.eveonline.com](https://developers.eveonline.com) with a callback such as
`http://127.0.0.1:8766/callback` and the scopes PodStack uses, then enter its client id and callback in
**Settings → EVE login**.

**Your data is saved**: PodStack shows every character's saved data at once and fetches fresh data from ESI in the
background, with "Updating 7 of 200" in the top bar while it does. **Settings → Data → ESI data** sets how old data
may get before it's fetched again (from as soon as ESI has newer data up to a week, for far fewer ESI calls with many
characters) and has **Refresh all now**.

**When PodStack asks for a new permission** (for example corporation contracts, used by buyback and courier
corporations), log the character in again with **Add character**. If you use your own EVE application, enable the
new scope on it first.

## Theming

**Settings → Appearance** offers three color sources, each turned into a complete Material 3 color scheme in dark,
light or system mode, with a choice of scheme variant and contrast:

- **Wallpaper**: colors from your desktop wallpaper through [matugen](https://github.com/InioX/matugen). With
  PodStack's template in your matugen config ([`packaging/matugen`](packaging/matugen)), PodStack matches the rest
  of your desktop exactly and re-themes live when your wallpaper changes.
- **EVE factions**: Amarr, Caldari, Gallente, Minmatar, Jove, ORE, CONCORD, EDENCOM, Triglavian, Sansha's Nation,
  Guristas, Angel Cartel, Blood Raiders and Serpentis.
- **Custom**: any color you pick.
- **Windows accent** (on Windows): your accent color from Windows Settings → Personalization → Colors, with light
  or dark following Windows.

## Your data and privacy

- PodStack talks to CCP (the EVE login servers, the ESI API and CCP's static data downloads), to GitHub once per
  start to see whether a newer PodStack is out (Settings → General → Updates turns that off) and, on Windows, to
download the update when you ask for it, to zKillboard about
  once an hour per character for its killmails, sending only the character's public ID (the switch on the Kills &
  Losses page turns that off), and to Discord only if you set up Discord alerts. There is no PodStack server,
  account, analytics or telemetry.
- Login tokens are stored in `auth.json` in PodStack's data folder, readable only by you. That folder holds your
  characters, plans, doctrines, contract history and settings; the cache folder holds prices, names and CCP's
  static data. Both stay on your computer:

  | | Linux | Windows |
  |---|---|---|
  | Data | `~/.local/share/podstack` | `%APPDATA%\PodStack Native` |
  | Cache | `~/.cache/podstack` | `%LOCALAPPDATA%\PodStack Native` |

- **Settings → Backup & restore** writes one password-protected file you can restore on another machine.
- Removing a character from PodStack revokes its login and deletes its data and skill plans. You can also revoke PodStack's access at any
  time from your EVE account's [third-party applications](https://community.eveonline.com/support/third-party-applications/)
  page.

## Building from source

You need a stable Rust toolchain and GTK 4.20 or newer (with its development files).

```sh
git clone https://github.com/tylort69/PodStack.git
cd PodStack
cargo run --release
```

On Windows, build in an [MSYS2](https://www.msys2.org) UCRT64 shell:

```sh
pacman -S git mingw-w64-ucrt-x86_64-{rust,gcc,pkgconf,cmake,nasm,gtk4,adwaita-icon-theme}
cargo run --release
```

`packaging/windows/bundle.sh dist/PodStack` then gathers the app and the GTK runtime into one folder, and
[`packaging/windows/podstack.iss`](packaging/windows/podstack.iss) turns that into the installer with
[Inno Setup](https://jrsoftware.org/isinfo.php). CI does both for every release.

| Variable | Use |
|---|---|
| `PODSTACK_DATA_DIR` | Use another data folder instead of `~/.local/share/podstack`. |
| `PODSTACK_CACHE_DIR` | Use another cache folder instead of `~/.cache/podstack`. |
| `PODSTACK_LOG` | Log level, for example `debug`. |
| `PODSTACK_OFFLINE` | Show the data on disk without refreshing any character (for the demo data). |
| `PODSTACK_SNAPSHOT` | Save the window to this PNG file after a few seconds and quit (CI uses it to check rendering). |

### Project layout

| Path | Contents |
|---|---|
| [`crates/core`](crates/core) | Everything without a user interface: EVE login, the ESI client with rate limiting, CCP's static data and its updates, and the calculations behind every page. |
| [`crates/app`](crates/app) | The GTK4 application: the window and navigation, Material 3 widgets, themes, and one module per page. |
| [`data`](data) | A bundled snapshot of CCP's static data, used until PodStack has downloaded a newer one. |
| [`packaging`](packaging) | The Arch PKGBUILD, desktop entry, matugen template and Hyprland rules. |
| [`legacy`](legacy) | The original Electron app this one grew from, kept for reference. |

### Development

```sh
cargo test                  # unit tests
cargo clippy --all-targets  # lints
```

To try PodStack without logging in, generate demo data (six characters with skills, half a year of contracts and
a doctrine library) into an empty folder and point PodStack at it:

```sh
cargo run -p podstack-core --example demo_data -- /tmp/podstack-demo/data /tmp/podstack-demo/cache
PODSTACK_OFFLINE=1 PODSTACK_DATA_DIR=/tmp/podstack-demo/data PODSTACK_CACHE_DIR=/tmp/podstack-demo/cache cargo run
```

To refresh the bundled static data from one of CCP's exports:

```sh
cargo run -p podstack-core --example convert_sde -- <unzipped static data folder>
```

[`CLAUDE.md`](CLAUDE.md) describes the architecture, data flow and UI conventions in more detail. Bug reports and
pull requests are welcome on [GitHub](https://github.com/tylort69/PodStack/issues).

## FAQ

**Is PodStack allowed by CCP?**
Yes. PodStack only reads your data through CCP's official ESI API, with the permissions you approve when you log
in. It never automates the game client.

**Does it work with Alpha characters?**
Yes. Training times account for Alpha clone training speed and skill limits, and PodStack alerts you when a
character has lapsed to Alpha.

**Why does the contract history start when I installed PodStack?**
CCP's API only lists the last 30 days of contracts. PodStack keeps everything it sees from the first refresh on,
so your history grows from then.

**A new expansion changed ships or industry. Do I need to update PodStack?**
No. PodStack checks CCP's static data releases every few hours and switches to a new one by itself. Rules that
CCP only publishes in patch notes (such as the industry tax rates) can be edited under Industry → Facilities.

**Windows or macOS?**
Windows 10 and 11 are supported: see [Install → Windows](#windows). macOS isn't built yet. The original Electron
PodStack is still available from [1234nin4321/PodStack](https://github.com/1234nin4321/PodStack/releases), and
both can be installed side by side.

**Where are the logs?**
Run PodStack with `PODSTACK_LOG=debug` on Linux to see them in the terminal. On Windows they're written to
`podstack.log` in `%LOCALAPPDATA%\PodStack Native`.

## Credits

PodStack began as a fork of [1234nin4321/PodStack](https://github.com/1234nin4321/PodStack), itself descended from
Cerebral, and has since been rewritten from the ground up in Rust.

EVE Online and the EVE logo are the registered trademarks of CCP hf. All rights are reserved worldwide. All other
trademarks are the property of their respective owners. EVE Online, the EVE logo, EVE and all associated logos and
designs are the intellectual property of CCP hf. All artwork, screenshots, characters, vehicles, storylines, world
facts or other recognizable features of the intellectual property relating to these trademarks are likewise the
intellectual property of CCP hf. CCP hf. has granted permission to PodStack to use EVE Online and all associated
logos and designs for promotional and information purposes on its website but does not endorse, and is not in any
way affiliated with, PodStack. CCP is in no way responsible for the content on or functioning of this application,
nor can it be liable for any damage arising from the use of this application.

## License

PodStack is free software under the [GNU Affero General Public License v3.0](LICENSE.md). Bundled fonts: Inter
(SIL Open Font License) and Material Icons (Apache 2.0); see [`assets/fonts/LICENSES.md`](assets/fonts/LICENSES.md).
