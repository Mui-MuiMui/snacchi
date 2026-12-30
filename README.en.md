<p align="center">
  <img src="docs/images/hero.svg" width="800" alt="snacchi">
</p>

<p align="center">
  <b>All your social feeds, side by side.</b><br>
  snacchi is a browser for Windows that shows X, Bluesky, Pommu, Chiact, mixi2, Crepu, and Misskey.io in columns.<br>
  It doesn’t use any social network’s API.
</p>

<p align="center"><a href="https://mui-muimui.github.io/snacchi/en/"><b>Manual and FAQ</b></a></p>

<p align="center"><a href="README.md">日本語</a> | English</p>

snacchi brings together social networks that you can only use in a browser. Each column is the site itself, so everything looks the way you’re used to, and you can post and reply as usual.

<p align="center">
  <img src="docs/images/demo.en.svg" width="800" alt="X, Pommu, and Chiact in columns, with an image being saved from the right-click menu">
</p>

## Supported sites

Any other site can also be opened in a column by entering its URL. For those sites, you can browse and use auto-refresh.

| Site | What it is | Browse | Copy URL | Save images | Save videos | New-post badges and notifications |
|---|---|:-:|:-:|:-:|:-:|:-:|
| X | | ✓ | ✓ | ✓ | ✓ | ✓ |
| Bluesky | | ✓ | ✓ | ✓ | ✓ | ✓ |
| Pommu | Japanese social network for anime and game fans, from the company behind the DLsite store | ✓ | ✓ | ✓ (as PNG) | – | ✓ |
| Chiact | Social network for artists and their fans, from the maker of Clip Studio Paint | ✓ | ✓ | ✓ (as PNG) | – | ✓ |
| mixi2 | Social network from the company behind mixi, a long-running Japanese social network | ✓ | ✓ | One at a time (as PNG) | One at a time | – |
| Crepu (くるっぷ) | Japanese social network for sharing manga, art, and fiction | ✓ | ✓ | – | – | ✓ |
| Misskey.io | The largest Japanese server on Misskey, an open-source social network | ✓ | ✓ | ✓ (WebP as PNG) | ✓ | ✓ |

On Bluesky, posts from people who host their data outside Bluesky’s own servers are saved with display-size images, and their videos can’t be saved. On Misskey.io, if an image or video is hidden as sensitive, reveal it before you save it.

## It’s just a browser

snacchi is not a client that fetches timelines through an API. It opens the sites themselves with the browser engine built into Windows (WebView2, the same engine as Edge).

- **No API keys or app permissions**: log in on each site’s own page, just like in your usual browser
- **Only the pages you have open**: snacchi doesn’t collect posts in the background. Auto-refresh only refreshes the open page
- **Your logins stay on your PC**: snacchi has no server

What snacchi adds is the column layout, the Copy URL and Save items in the right-click menu, and badges for new posts. To do this, it reads the open page and the data that page received, on your PC. snacchi itself connects to the internet only to save images and videos, to get a favicon when you choose one as a column’s icon, and to check GitHub for new versions and update.

## Features

- **Columns side by side**: drag to change their width and order, or set an exact width in Settings. Your layout is still there the next time you open snacchi
- **Column icons**: use any image or the site’s favicon as a column’s icon. Change it from the column’s “…” menu
- **Search sites**: type your search once to open each site’s search page in its own column. It works on X, Bluesky, Pommu, Chiact, mixi2, Crepu, and Misskey.io. On Misskey.io, press the search button on the page to see the results
- **Start page**: open a list or another page, then choose “Set as start page” in the column’s “…” menu to start there every time. If you view a list in the tabs at the top of X’s Home, choose “Set this list as start page” to open that list’s own page from the next start
- **Column sets**: group columns into named sets, such as “Art” and “Friends”. Add them under “Column sets” in Settings, and switch with the buttons above the columns. Choose “Edit” next to a set to add, reorder, or close columns. When adding, you can pick columns from your other sets or accounts whose columns you’ve closed. You can also move or copy a column to another set from its “…” menu. Logins are shared between sets, and notifications arrive even while another set is open
- **Multiple accounts**: each profile has its own login, so you can keep two accounts on the same site next to each other
- **Save with a right-click**: save one image, all images in a post, or a video. The table above shows what works on each site. File names include the account name and the image ID
- **Save posts you like**: when you like a post, its images and videos are saved automatically. Turn this on in the column’s “…” menu. It works on X, Bluesky, Pommu, Chiact, and Misskey.io. On Chiact and Misskey.io, saving starts when you add a reaction
- **Save for later**: right-click a post (long-press on Android) to add it to one list for all your sites. Each entry shows the start of the text and a small image (no image for Crepu), and you can search the list or filter it by site and tag. The list stays on your own PC and phone. You can sync it, along with your profile names and icons, between a PC and phone on the same Wi-Fi (off by default)
- **Copy clean post URLs**: tracking parameters such as `?s=` are left out
- **Copy post text** (Android): long-press a post to copy all of its text or just a part
- **Keyboard shortcuts** (Windows): jump to a column with Ctrl+1–9, reload with Ctrl+R, and more. The full list is in Settings
- **Open copied URLs**: copy a post’s URL and press a button to open it in that site’s column
- **Open links from other apps** (Android): links to posts on supported sites can open in snacchi. Choose the sites with “Open phone settings” in snacchi’s settings
- **Open a URL from the command line** (Windows): `snacchi.exe <URL>` opens a supported site’s URL in its column. This also works with tools that pick an app for each URL. If you have several columns for the same site, add an ID, as in `snacchi.exe --column c2 <URL>`, to open that column without being asked. To see and copy IDs, go to “Column sets” in Settings and select “Edit”. Reordering a column or moving it to another set keeps its ID. Adding the column again or importing a settings file gives it a new one
- **Auto-refresh**: every 1, 5, or 15 minutes, set for each column. It waits while you’re scrolled down reading or have unsent text, and columns refresh at different times. Refreshing many columns at short intervals can get your account limited or suspended, so use a longer interval if you have many
- **New-post alerts**: columns get a badge, and you can turn on Windows notifications. Pommu and Chiact need auto-refresh to be on. Not available for mixi2
- **Notifications after you close the window** (Windows): turn this on under “Startup and closing” to keep snacchi in the system tray. snacchi can also open when your PC starts
- **Quiet hours**: pause notifications at night, for example. Badges keep counting, and when quiet hours end, one notification sums up what you haven’t seen
- **Move your setup**: export your columns and settings to a file and import it on another PC or on Android. Logins aren’t included, so log in again there
- **Lower memory use**: columns you haven’t looked at for a while are paused. Columns with auto-refresh or notifications keep running, but columns with only auto-refresh stop while another set is open
- **English and Japanese**: snacchi follows your system language. You can also choose the language in Settings

There’s also an Android version (Android 12 or later). It’s tested on Android 17. On foldables, columns appear side by side when the phone is open, and one at a time when it’s closed.

## Getting started

Download snacchi from the [releases page](https://github.com/Mui-MuiMui/snacchi/releases/latest).

- **Windows**: put `snacchi.exe` in any folder and run it. There’s nothing to install. The first time, you may see “Windows protected your PC” because `snacchi.exe` isn’t signed. Select “More info”, then “Run anyway”. Only run a copy you downloaded from the releases page above
- **Android**: open `snacchi.apk` to install it. The first time, allow installs from the app you downloaded it with

Press “+”, choose a site, and log in inside the column. snacchi tells you when a new version is out. You can also update later with the “Update to x.y.z” button at the top of Settings, or select “Check for updates” there to check right away.

For help with the warnings during installation, and for how to use each feature, see the [manual](https://mui-muimui.github.io/snacchi/en/), which has screenshots.

## Building from source

You need [Node.js](https://nodejs.org/) 22 or later, [pnpm](https://pnpm.io/), and [Rust](https://www.rust-lang.org/tools/install).

```powershell
pnpm install
cd desktop
pnpm tauri build --no-bundle
```

This creates `desktop/src-tauri/target/release/snacchi.exe`. For Android, see [CLAUDE.md](CLAUDE.md) (in Japanese).

## Where your data is stored

| Data | Location |
|---|---|
| Columns and settings | `%APPDATA%\app.snacchi` |
| Logins | `%LOCALAPPDATA%\app.snacchi` |
| App name and icon registered for notifications | `HKEY_CURRENT_USER\Software\Classes\AppUserModelId\app.snacchi` in the registry |
| Saved images and videos | `snacchi` in your Pictures folder (you can change this in Settings) |

## For developers

snacchi is built with Tauri v2 (Rust) and React. Site-specific code lives in TypeScript adapters. These documents are in Japanese.

- [Requirements](docs/requirements.md)
- [Architecture](docs/architecture.md)
- [Commands and development rules](CLAUDE.md)

## License

[MIT License](LICENSE). Licenses of bundled libraries are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

---

snacchi is an unofficial app made by one person. It isn’t affiliated with any of these social networks.
