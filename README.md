# DanScan

A fast local network scanner for macOS, Linux and Windows. It lists the devices on
your network with their names, manufacturers and open ports, and it does not need
administrator rights to scan.

![DanScan showing a scanned network](docs/screenshot.png)

*The devices in this screenshot are made up.*

## Features

- Picks your main network and its address range; any other interface or range can be
  chosen and saved in **Config**.
- Shows IPv4, IPv6 and MAC addresses, manufacturer, model, and DNS, mDNS and SMB names.
- Scans a device's TCP ports: common ones, all of them, or your own list.
- Remembers the hostnames, comments and URLs you give a device.
- Right-click a device to open it in a browser or copy its details.
- Columns can be resized (double-click a divider to fit) and hidden (right-click the header).

## Install

Download the file for your system from the
[latest release](https://github.com/That-Dude/danscan/releases/latest).

| System | File | First start |
| --- | --- | --- |
| macOS (Apple silicon and Intel) | `.dmg` | Drag DanScan to Applications and open it. When macOS blocks it, go to System Settings › Privacy & Security and choose **Open Anyway**. Allow **Local Network** access when asked. |
| Windows 10/11 (64-bit) | `-setup.exe` | If Windows warns about an unknown publisher, choose **More info**, then **Run anyway**. |
| Ubuntu 22.04+, Debian 12+ (64-bit) | `.deb` | `sudo apt install ./DanScan_*_amd64.deb` |
| Other Linux (64-bit) | `.AppImage` | Make it executable (`chmod +x`), then run it. |

The warnings appear because the apps are not signed with a paid developer certificate.
`SHA256SUMS.txt` in each release lists the checksums of the files.

## Build

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or later, and
[Tauri's prerequisites](https://tauri.app/start/prerequisites/) for your system.

    npm install
    npm run tauri dev        # run it
    npm run tauri build      # make an installer, in src-tauri/target/release/bundle

On Linux, `scripts/install-linux.sh` then installs that build for the current user.

Tests, and a scan in the terminal:

    npm test
    cd src-tauri
    cargo test
    cargo run --example scan [interface] [from] [to]

### Making a release

Set the new version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
`package.json`, commit, and push a matching tag such as `v0.2.0`. GitHub tests and builds
DanScan for all systems and prepares a draft release to check and publish.

## How it works

The interface is React and Tailwind in a [Tauri 2](https://tauri.app) window. The
scanner is Rust and calls no external programs; start reading at
`src-tauri/src/scan/mod.rs`.

1. Every address is pinged without elevated rights. This also makes the system look up
   each device's MAC address.
2. The system's ARP and IPv6 neighbour tables supply the addresses, including those of
   devices that ignore pings.
3. Each device found is asked for its names over DNS, mDNS and NetBIOS, while mDNS
   services are browsed for friendly names and models.

The dot in the Ping column is green if the device replied, yellow if it is only in the
neighbour table (asleep, ignoring pings, or recently gone), and grey if the latest scan
missed it.

## Good to know

- **Yellow dots everywhere, or port scans that fail:** something is blocking DanScan. On
  macOS check System Settings › Privacy & Security › Local Network. On any system, check
  firewall apps.
- **Missing MAC addresses:** they are only visible on a directly connected network.
- **"Locally administered" vendor:** software chose that MAC address, as phones do for
  privacy, so it does not reveal the manufacturer.
- **Privacy:** scans stay on your network. Only the public IP lookup contacts an outside
  service ([ipwho.is](https://ipwho.is)), and only when you press its button.
- **Linux:** unprivileged pings must be allowed (`net.ipv4.ping_group_range`), as they are
  on most distributions.
- `npm update oui-data && npm run update:oui` refreshes the manufacturer list, which comes
  from the IEEE through [oui-data](https://github.com/silverwind/oui-data).

Only scan networks you own or have permission to scan.

## Licence

[MIT](LICENSE). The manufacturer list is from
[oui-data](https://github.com/silverwind/oui-data), under its
[BSD 2-Clause licence](src-tauri/resources/oui-data.LICENSE).
