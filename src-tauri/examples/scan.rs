//! Runs the scanner in a terminal: `cargo run --example scan [interface] [from] [to]`

use std::{collections::BTreeMap, sync::Mutex, time::Instant};

use danscan_lib::{
    interfaces,
    scan::{self, IpRange, ScanEvent},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let all = interfaces::list();
    for i in &all {
        println!("{i:?}");
    }
    let chosen = match args.first() {
        Some(name) => all.iter().find(|i| &i.name == name),
        None => all.first(),
    }
    .ok_or("no such interface")?;
    let from = args.get(1).map_or(Ok(chosen.from), |s| s.parse())?;
    let to = args.get(2).map_or(Ok(chosen.to), |s| s.parse())?;

    let started = Instant::now();
    let devices = Mutex::new(BTreeMap::new());
    scan::run(&chosen.name, IpRange::new(from, to)?, |event| match event {
        ScanEvent::Device { device } => {
            devices.lock().unwrap().insert(device.ip, device);
        }
        ScanEvent::Resolving => println!("swept in {:.1?}", started.elapsed()),
        ScanEvent::Progress { .. } => {}
    })
    .await?;

    for d in devices.lock().unwrap().values() {
        println!(
            "{:<15} v6={} {:<17} {:>7} {:<30.30} {:<26.26} {:<28.28} {:<12} {:<8} {:?}",
            d.ip.to_string(),
            d.ipv6.len(),
            d.mac.as_deref().unwrap_or("-"),
            d.ping_ms.map_or("-".into(), |ms| format!("{ms:.1}ms")),
            d.vendor.as_deref().unwrap_or("-"),
            d.model.as_deref().unwrap_or("-"),
            d.dns_name.as_deref().unwrap_or("-"),
            d.smb_name.as_deref().unwrap_or("-"),
            d.smb_domain.as_deref().unwrap_or("-"),
            d.mdns_names,
        );
    }
    println!("{} devices in {:.1?}", devices.lock().unwrap().len(), started.elapsed());
    Ok(())
}
