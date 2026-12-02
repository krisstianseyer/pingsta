## Pingy Fingers

A quiet, tray-first latency monitor for Windows and Linux.

### Renamed from Pingsta

Version 2.0.0 is the former Pingsta under a new name. The app identifier changes to `com.krisstian.pingyfingers`, so settings and the 24-hour history start fresh; existing installs keep working but do not migrate their data. The source repository is now `krisstianseyer/pingy-fingers`, and the signed updater follows that repository.

### Highlights

- ICMP monitoring for up to 100 hosts, IPs, and DNS servers, each with its own interval and timeout.
- Green / amber / red reply dot plus a second dot that compares the latest reply with a rolling 250-sample median.
- Per-row 24-hour sparkline, stored locally in SQLite.
- Desktop notifications for down, recovery, slow, spike, and summary changes — state changes only.
- Tray icon tinted by overall health, with Show / Check now / Pause / Quit.
- Starts at login, hidden in the tray, with no admin rights required.
- Signed Windows self-updates with configurable automatic checks.
- Evenly distributed checks: when entries share the global interval, each one gets its own slot (e.g. 30 s across 6 entries checks one every 5 s).
- Light, dark (soft gray), and system themes, plus Compact / Normal / Large UI sizing.
- A 50% wider default window so hostnames, timings, and sparklines have room to breathe.
- The network-health headline turns green when every enabled target is in the green.
- Hover tooltips explain every setting in the Settings panel.
- The target being checked, or next in line, carries a horizontal accent line.
- Focus highlight is selectable: underline, or a brand border with a tinted background.
- Per-target totals for the stored history window: pings sent, successful responses, failed responses, and slow responses. Each metric has its own explanatory tooltip, and the line can be toggled in Settings → History & data.
- The title bar now reports the actual build version.

### Packages

- Windows: NSIS installer (per-user) and portable `.exe`.
- Debian / Ubuntu: `.deb`.
- Fedora / RHEL: `.rpm`.

Linux packages update through the system package manager. Windows builds self-update through the signed Tauri updater.

See the README for configuration, data locations, and build instructions.
