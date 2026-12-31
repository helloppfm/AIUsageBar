# AI Usage Bar

**English** · [한국어](README.ko.md)

AI Usage Bar shows Codex, Claude Code, Grok Build and Antigravity CLI (AGY) usage on your Windows taskbar. **It supports horizontal and vertical taskbars**, including taskbars on the left or right edge of your screen.

> **Low memory use** — AI Usage Bar averaged **3.3 MiB of private RAM** on Windows 11. [How we measured](#memory-usage)

A single native Rust executable displays the widget on the primary monitor. Click it to see how much of each limit you have used, when it resets and how many tokens you have used today.

## Screenshots

Windows 11 with sample usage data. Click an image for the full-resolution PNG.

<a href="docs/screenshots/horizontal.png"><img src="docs/screenshots/horizontal.png" width="528" alt="Horizontal taskbar widget with four usage percentages and reset countdowns"></a>

| Vertical taskbar & menu | Usage details |
| :---: | :---: |
| <a href="docs/screenshots/vertical-en.png"><img src="docs/screenshots/vertical-en.png" width="154" alt="Vertical taskbar widget"></a><br><a href="docs/screenshots/menu-en.png"><img src="docs/screenshots/menu-en.png" width="230" alt="Right-click menu with language and startup settings"></a> | <a href="docs/screenshots/details-en.png"><img src="docs/screenshots/details-en.png" width="438" alt="5-hour and weekly limits, reset times and today's token counts"></a> |

## Get started

1. Put `AIUsageBar.exe` in a folder you plan to keep. If you have the source code, [build the executable](#build) first.
2. Run the app under the Windows account you use for your CLIs. No installer or administrator privileges are required.
3. English is the default. To switch to Korean, right-click the widget or its notification area icon and choose **언어 / Language → 한국어**. Changes take effect immediately and persist across sessions.

### Start at Windows sign-in

Right-click the widget and select **Start at Windows sign-in**. A check mark shows that this copy is registered. Select it again to turn it off. Closing AI Usage Bar leaves the startup setting unchanged.

This setting applies only to your Windows account. It registers the full executable path under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` as `AIUsageBar`. Keep the file at that path. Before moving or deleting it, turn off automatic startup. After moving it, open the new copy and enable startup again.

For scripted setup, use `AIUsageBar.exe --enable-startup` or `AIUsageBar.exe --disable-startup`. Both commands update the registration and exit. A successful change returns exit code 0.

### Upgrade from UsageRail

AI Usage Bar was previously named UsageRail. Run `AIUsageBar.exe` once: it closes a running UsageRail, keeps your settings and moves automatic startup to the new executable. You can then delete `UsageRail.exe` and the `%LOCALAPPDATA%\UsageRail` folder.

## Taskbar controls

| Action | Result |
| --- | --- |
| Left-click | Open usage details. Click a metric at the bottom to change the widget. |
| Drag | Move along the taskbar. Horizontal and vertical positions are saved separately. |
| Right-click | Change layout, metric, language or startup. Refresh, reset the position or exit. |
| F5 / Esc in the details window | Refresh now / close the window. |

**Follow taskbar orientation** uses a row on top or bottom taskbars and a column on left or right taskbars. Choose **Horizontal** or **Vertical** to override it. AI Usage Bar draws an overlay and leaves the Windows taskbar orientation unchanged. If it covers an icon, drag it to a free area. A forced layout may extend onto the desktop.

## Read the numbers

- **38%** means 38% of the displayed allowance has been used. Choose **Prefer 5-hour usage** or **Prefer weekly usage**. When that window is unavailable or expired, the widget shows another valid limit if available.
- **3:45 / 5h** means the five-hour limit resets in 3 hours and 45 minutes. **2d 4h / 7d** means the weekly reset is 2 days and 4 hours away. The final minute shows as `0:01`. Details include the local reset date and time when available.
- **Today's tokens** estimates local CLI usage since midnight. The widget falls back to this count when it cannot read a limit. Choose this metric to use the same unit for all four services.
- **K / M / B** mean thousands, millions and billions. **0** can mean there is readable history but no usage recorded today. **—** means no readable value.

AI Usage Bar checks local records about once a minute and queries Codex, Grok and AGY limits about every five minutes. Select **Refresh now** to query them immediately. The header shows when the app refreshed. Each service's timestamp shows when its limit was sampled. If a Codex query fails, the app keeps the most recent limit it has from a live query or the session logs. Claude readings can lag until its CLI updates the local record.

## Data sources and privacy

| Service | Limit source | Local token estimate |
| --- | --- | --- |
| Codex | `account/rateLimits/read` from `codex app-server`, or session `token_count.rate_limits` when newer or when the query fails | Changes in cumulative totals in `~/.codex/sessions` JSONL files |
| Claude Code | `cachedUsageUtilization` in `~/.claude.json` | Input, output and cache tokens from `~/.claude/projects`, deduplicated by message |
| Grok Build | `grok usage --json` | Completed turns in `updates.jsonl` under `~/.grok/sessions` |
| AGY | Gemini group from `agy usage --json` | Generation metadata across models in SQLite files under `~/.gemini/antigravity-cli/conversations` |

`~` is your Windows home folder. The app respects `CODEX_HOME`, `CLAUDE_CONFIG_DIR` and `GROK_HOME`. Limit availability depends on CLI version and account eligibility. See [Grok CLI support](https://forum.cursor.com/t/enable-grok-usage-json-for-plan-usage-limits-outside-the-interactive-tui/181335) and [Antigravity model quotas](https://antigravity.google/docs/cli/commands/usage/).

Local totals can differ from billed usage due to caching, missing or compressed logs and CLI format changes. AGY estimates pair response steps with generation records in sequence. Activity on the web or other devices may count against account limits but is absent from this PC's local totals.

AI Usage Bar reads local records into memory and does not ask for API keys. The installed Codex, Grok and AGY CLIs may contact their services using existing sign-ins. Language, position and display preferences are saved in `%LOCALAPPDATA%\AIUsageBar\settings.json`. Windows stores startup registration separately.

## Memory usage

We sampled the Windows 11 Pro x64 release build of `AIUsageBar.exe` 61 times at roughly one-second intervals after it had been running for over five minutes. Automatic refresh was on. These figures cover the widget process alone and exclude separate CLI processes.

The private working set ranged from **2.9 to 3.5 MiB** and averaged **3.3 MiB**. Usage varies with session history and refresh activity.

To repeat the measurement, sample the `Process(AIUsageBar)\Working Set - Private` counter in Windows Performance Monitor. Divide bytes by 1,048,576 to get MiB.

## Build

Use Windows x64 with stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\AIUsageBar.exe
```

The x64 MSVC build statically links SQLite and the MSVC runtime. You can copy just the executable. Tested on Windows 11 x64.
