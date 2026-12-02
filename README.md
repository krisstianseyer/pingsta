# Pingy Fingers

A small, quiet latency monitor for Windows and Linux. Add the hosts, DNS servers, and IP addresses you care about, and Pingy Fingers pings each one on its own schedule. A green, amber, or red dot shows the latest reply; a second dot compares that reply with the target's rolling median.

![Pingy Fingers main window](assets/screenshot-main.png)

## What it does

- **Multiple targets, independent cadence.** Defaults are Google DNS, Cloudflare DNS, Quad9, `www.google.com`, `cloudflare.com`, loopback, localhost, and your detected LAN gateway. Add up to 100, rename, reorder, disable, or set a per-target interval and timeout.
- **ICMP latency.** Hostnames are resolved before each ping, then pinged by address. IPv4 and IPv6 are supported. Unprivileged — no admin rights and no raw sockets.
- **Traffic-light status.** Green at or below the green threshold (100 ms by default), amber up to the yellow threshold (300 ms), red above it or on timeout (3 s). All thresholds are configurable.
- **Rolling median.** Each target keeps its last 250 successful samples. After 10 samples, the second dot turns amber when the latest reply is more than 2× the median **and** at least 75 ms above it. It turns red when the last check timed out. The window, warm-up, multiplier, and floor are all editable.
- **Local history.** A 24-hour SQLite history powers the per-row sparkline. Retention is configurable from 1 to 168 hours. Nothing leaves the machine.
- **Desktop notifications.** Target down, recovery, new slow state, latency spike, and overall summary changes. State-change only — no repeats. Notifications can be suppressed while the window is focused.
- **Tray by default.** Close quits. Minimize goes to the taskbar or tray, your choice. The tray menu offers Show, Check now, Pause/Resume, and Quit, and its icon is tinted by overall health.
- **Start at login.** Enabled on first launch; starts hidden in the tray. Uses the current user's login session — no Windows service, no admin prompt. Linux uses XDG autostart.
- **Self-updating (Windows).** Signed Tauri updater artifacts from GitHub Releases, with settings for automatic checks, check on launch, and cadence. Linux packages update through the system package manager.

## Status dots

| Dot | Green | Amber | Red | Grey |
| --- | --- | --- | --- | --- |
| Latest reply | Within green threshold | Above green, within yellow | Above yellow or no reply | Pending / disabled |
| Median baseline | Within rule | Spike vs median | Last check timed out | Warming up |

Hover a row for the resolved address, last check time, and error detail. Click a row to edit it. Drag rows to reorder.

## Install

Download the latest release:

- **Windows:** `Pingy_Fingers_<version>_x64-setup.exe` (per-user NSIS installer) or `Pingy_Fingers_<version>_windows_x64_portable.exe`.
- **Debian / Ubuntu:** `Pingy_Fingers_<version>_amd64.deb` — `sudo apt install ./Pingy_Fingers_*.deb`.
- **Fedora / RHEL:** `Pingy_Fingers-<version>-1.x86_64.rpm` — `sudo dnf install ./Pingy_Fingers-*.rpm`.

Windows builds need the WebView2 runtime, which ships with Windows 10/11 and is installed by the NSIS package. Linux builds need WebKitGTK 4.1 and an app-indicator implementation, which the packages declare.

### Updates on Linux

Tauri's in-place updater only supports Windows (NSIS) in this build. Linux builds check the public GitHub release feed and link you to the newest packages; installation still goes through `apt`/`dnf`. The release workflow publishes both formats for every tag.

## Build from source

Requirements: Node 22+, Rust 1.90+, and the platform WebView prerequisites.

```bash
npm install
npm run tauri dev
```

Windows installer:

```bash
npm run tauri build -- --bundles nsis
```

Debian/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev rpm
npm run tauri build
```

Fedora:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
  libappindicator-gtk3-devel librsvg2-devel rpm-build
npm run tauri build
```

Release artifacts are produced by GitHub Actions on `v*` tags. The workflow needs these repository secrets:

- `TAURI_SIGNING_PRIVATE_KEY` — contents of the Tauri updater private key.
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — its password.

The matching public key is committed in `src-tauri/tauri.conf.json`.

### Where data lives

- Windows: `%APPDATA%\com.krisstian.pingyfingers`
- Linux: `~/.local/share/com.krisstian.pingyfingers`

Settings and targets are plain JSON; samples are in `history.db`.

## Notes

- Default check interval is 30 seconds, with per-target overrides from 5 seconds to 1 hour.
- The default LAN gateway is detected on first launch; if detection fails it falls back to `192.168.1.1`.
- Pings use the system `ping` binary, so corporate environments that block ICMP will show timeouts even when TCP works. That is a network policy issue, not a bug.
- Pingy Fingers never sends target data anywhere. The only network calls are the ICMP probes, system DNS resolution, and GitHub update checks.

## License

MIT
