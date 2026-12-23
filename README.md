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

Build it from source, as described below. Nothing is signed with a paid developer
certificate, so an app copied from another computer triggers a warning the first time.

| System | Result of a build | Notes |
| --- | --- | --- |
| macOS | `DanScan.app`, `.dmg` | Allow **Local Network** access when asked |
| Linux | `.deb`, or `scripts/install-linux.sh` for one user | Needs WebKitGTK 4.1 |
| Windows 10/11 | `DanScan_x64-setup.exe` | Allow DanScan in the firewall if asked |

The **Windows** workflow in the Actions tab builds the Windows installer, for those
without a Windows PC. Download it from the finished run.

## Build

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 or later, and
[Tauri's prerequisites](https://tauri.app/start/prerequisites/) for your system.

    npm install
    npm run tauri dev        # run it
    npm run tauri build      # make an installer, in src-tauri/target/release/bundle

Tests, and a scan in the terminal:

    npm test
    cd src-tauri
    cargo test
    cargo run --example scan [interface] [from] [to]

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
