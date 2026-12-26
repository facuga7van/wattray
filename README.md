# wattray

Battery level of your wireless peripherals, right in the Windows tray. **[wattray.wampaland.com.ar](https://wattray.wampaland.com.ar)**

![wattray in the tray: headset at 75 %, mouse at 96 %](docs/tray.png)

Your headset, mouse, keyboard or gamepad gets its own tray icon: a glyph for the device type on the left, the battery percentage on the right. No vendor apps, no installer, nothing running in the background except one ~305 KB exe that uses about 2 MB of memory.

## Features

- One icon per device: headset, mouse, keyboard, gamepad or speaker.
- Reads battery straight from the device over Bluetooth, Logitech HID++, SteelSeries, Corsair, HyperX and Razer protocols.
- Checks every 2 minutes, and right away when a device is plugged in or removed. Idle the rest of the time.
- One Windows notification when a device drops to 10 % (respects Do not disturb).
- Remembers the last values, so a sleeping mouse shows up right after boot. Rescans when the PC wakes from sleep.
- Starts with Windows and adds itself to the Start menu.
- Sharp hand-drawn pixel-art digits at 100–125 % display scaling.

## Install

1. Download `wattray.exe` from [Releases](https://github.com/facuga7van/wattray/releases).
2. Put it somewhere permanent, e.g. `%LOCALAPPDATA%\Programs\wattray\`. wattray registers itself from wherever it runs, so moving it later is fine: just run it again from the new place.
3. Run it. The exe is not code-signed, so SmartScreen may warn the first time: *More info → Run anyway*.

That's it. From now on it starts with Windows.
<!-- winget-install -->

## Usage

| Action | What it does |
|---|---|
| Hover an icon | Shows the device name and exact percentage |
| Left click | Refreshes all devices now |
| Right click | Menu with Licenses and Exit |

**Reading the icon**

| Look | Meaning |
|---|---|
| White (black on a light taskbar) | Battery above 20 % |
| Amber | 20 % or less |
| Red | 10 % or less |
| Green | Charging |
| `F` | Full (100 %) |

**Closed it by accident?** Search "wattray" in the Start menu and open it again.

**Icons hidden behind `^`?** Windows 11 hides new tray icons, so wattray pins each device's icon to the taskbar the first time it shows up. If you'd rather hide one, drag it into `^` or turn it off in *Settings → Personalization → Taskbar → Other system tray icons*. Windows remembers your choice and wattray never overrides it.

**Don't want it at startup?** Disable it in *Task Manager → Startup apps*. wattray respects that.

**Device asleep?** A paired Logitech device that is asleep keeps showing its last value, and wattray checks every 20 s until it wakes.

## Supported devices

| Protocol | Devices | Tested on |
|---|---|---|
| Bluetooth | Anything Windows shows a battery for in *Settings → Bluetooth* | Xbox Wireless Controller |
| Logitech HID++ 2.0 | Logitech mice, keyboards and headsets on Lightspeed, Unifying or Bolt receivers, or plugged in | PRO X Superlight 2 (Lightspeed) |
| SteelSeries | Arctis Nova Pro, Nova 7, Nova 5, Nova 3P/3X, Arctis 7+, Arctis 7 / Pro, Arctis 1 / 7X / 7P, Arctis 9 | Arctis Nova Pro Wireless |
| SteelSeries mice | Aerox 3 / 5 / 9 Wireless, Prime Wireless, Prime Mini Wireless, Rival 3 Wireless (and Gen 2) | not yet |
| Corsair | Void family (Void, Void Pro, HS70...), Void Wireless V2, Virtuoso Max, HS80 Max, Virtuoso XT, Virtuoso SE; Slipstream mice (Dark Core RGB Pro / SE, Harpoon, M65 Ultra) | not yet |
| HyperX | Cloud II / III / III S Wireless, Cloud Alpha / Alpha 2 Wireless, Cloud Flight, Cloud Stinger 2 Wireless; Pulsefire Haste 2 Wireless, Saga Pro, Dart | not yet |
| Razer | Wireless mice and keyboards using Razer's standard protocol | Viper V3 Pro (HyperSpeed) |
| CompX mice | Budget wireless mice on CompX receivers: Pulsar, VXE / ATK, LAMZU, VGN, Scyrox, Attack Shark R11, Redragon, Hitscan and more | not yet |
| Glorious | Model O / O- / D / D- Wireless | not yet |
| ASTRO A30 | Through its USB transmitter. The % comes from the battery updates the headset sends, so it shows after the first one (plugging or unplugging the charging cable sends one) | ASTRO A30 |
| Logitech G HUB | Anything G HUB shows a battery for, while G HUB is running (including ASTRO A50 X and A50 Gen 5) | not yet |
| Standard HID battery | Any dongle or device that reports its battery the standard USB way (HID Battery Strength) | not yet |

"Not yet" means the reader was written from public protocol notes and nobody has confirmed it on the real device: if you own one, the `--debug` output in an issue helps a lot. Other 2.4 GHz dongles use their maker's own protocol and need it added one by one. Protocol facts (USB ids, command bytes, reply layouts) come from the projects in [THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES) and from [HeadsetControl](https://github.com/Sapd/HeadsetControl), [Solaar](https://github.com/pwr-Solaar/Solaar) and [OpenRazer](https://github.com/openrazer/openrazer); each file in `src/readers` names its own sources.

## Troubleshooting

Run these from a terminal:

```
wattray.exe --once     # print what it reads and exit
wattray.exe --debug    # same, plus every HID report in hex and a list of all HID devices
wattray.exe --listen VID:PID 60   # print everything one device sends for 60 s (read-only)
```

If a device is missing or reads wrong, [open an issue](https://github.com/facuga7van/wattray/issues/new?template=device.yml) with the `--debug` output.

## Uninstall

```
wattray.exe --uninstall
```

It closes wattray and removes its startup entry, Start menu shortcut and saved values. Then delete `wattray.exe`.

## Build

```
cargo build --release
```

Rust stable, MSVC toolchain. The CRT is linked statically, so the exe runs without the VC++ redistributable.

## License

[MIT](LICENSE). Work by others: [THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES).
