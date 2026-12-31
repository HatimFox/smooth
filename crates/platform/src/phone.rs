//! The phone of the user. Phone Link writes a card about it for the Start menu of Windows; Bluetooth knows whether it
//! is near, and how full its battery is.
use crate::apps::{wait_loop, Source};
use crate::Post;
use smooth_core::phone::{card, Card, Paired, Phone};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Devices::Bluetooth::BluetoothDevice;
use windows::Devices::Enumeration::*;
use windows::Foundation::TypedEventHandler;

/// Asks Phone Link to write its card again, as the Start menu does when it opens. Shows nothing.
const REFRESH: &str = "ms-phone:startup?ref=StartMenu";

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\LocalState\StartMenu"))
}

fn read() -> Option<Card> {
    card(&std::fs::read_to_string(folder()?.join("StartMenuCompanion.json")).ok()?)
}

fn paired() -> Vec<Paired> {
    crate::net::paired().into_iter().filter(|d| d.kind == smooth_core::bluetooth::DeviceKind::Phone).map(|d| Paired { name: d.name, connected: d.connected, battery: d.battery }).collect()
}

/// Slow; for a worker thread.
pub fn look() -> Phone {
    Phone::new(read(), &paired())
}

/// Have the card brought up to date, if there is one.
pub fn refresh() {
    if folder().is_some_and(|f| f.is_dir()) {
        crate::util::thread("phone-refresh", || {
            crate::util::open(REFRESH);
        });
    }
}

/// Tells when a paired device comes, goes, or has another battery level.
fn follow(selector: &HSTRING, property: &HSTRING, kind: DeviceInformationKind, tell: &Sender<()>) -> Result<DeviceWatcher> {
    let props: windows_collections::IIterable<HSTRING> = vec![property.clone()].into();
    let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(selector, &props, kind)?;
    let t = tell.clone();
    w.Added(&TypedEventHandler::new(move |_, _| {
        let _ = t.send(());
        Ok(())
    }))?;
    // Windows only reports changes to somebody who listens to all three.
    for removed in [false, true] {
        let t = tell.clone();
        let heard = TypedEventHandler::new(move |_, _| {
            let _ = t.send(());
            Ok(())
        });
        if removed {
            w.Removed(&heard)?;
        } else {
            w.Updated(&heard)?;
        }
    }
    w.Start()?;
    Ok(w)
}

/// Reports the phone, and again whenever something about it has changed; sleeps in between.
pub fn watch(post: Post<Phone>) {
    crate::util::thread("phone", move || {
        let (tx, rx) = channel();
        let _ = tx.send(());
        let t = std::sync::Mutex::new(tx.clone());
        crate::util::thread("phone-card", move || {
            let changed = move |()| {
                let _ = t.lock().unwrap().send(());
            };
            wait_loop(folder().and_then(|f| Source::writes(&f)).into_iter().collect(), None, std::sync::Arc::new(changed));
        });
        // They stop when they are dropped.
        let _near = BluetoothDevice::GetDeviceSelectorFromPairingState(true).and_then(|s| follow(&s, crate::net::CONNECTED, DeviceInformationKind::AssociationEndpoint, &tx));
        let _level = follow(crate::net::DRIVERS, crate::net::BATTERY, DeviceInformationKind::Device, &tx);
        let mut last = None;
        while rx.recv().is_ok() {
            // Changes come in bunches, and the card may still be half written.
            while rx.recv_timeout(Duration::from_millis(400)).is_ok() {}
            let now = look();
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                post(now);
            }
        }
    });
}
