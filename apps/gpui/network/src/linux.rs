//! NetworkManager's `Metered` property on the system bus.

use crate::Cost;
use std::sync::mpsc;
use std::thread;
use zbus::blocking::{Connection, Proxy, proxy};
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::zvariant::OwnedValue;

const MANAGER: &str = "org.freedesktop.NetworkManager";

pub fn watch(report: impl Fn(Cost) + Send + 'static) {
    let _ = thread::Builder::new()
        .name("podlist-network-cost".into())
        .spawn(move || {
            let _ = follow(&report);
            // No system bus, or it went away.
            report(Cost::Unknown);
        });
}

fn follow(report: &impl Fn(Cost)) -> zbus::Result<()> {
    let bus = Connection::system()?;
    let manager: Proxy<'static> = proxy::Builder::new(&bus)
        .destination(MANAGER)?
        .path("/org/freedesktop/NetworkManager")?
        .interface("org.freedesktop.DBus.Properties")?
        .cache_properties(CacheProperties::No)
        .build()?;
    // Before the first read, so that no change falls between them.
    let properties = manager.receive_signal("PropertiesChanged")?;
    let owners = manager.receive_owner_changed()?;
    let (changed, changes) = mpsc::channel();
    let restarted = changed.clone();
    thread::spawn(move || {
        properties
            .map(|_| changed.send(()))
            .all(|sent| sent.is_ok())
    });
    thread::spawn(move || owners.map(|_| restarted.send(())).all(|sent| sent.is_ok()));
    loop {
        // One read for a burst of changes.
        while changes.try_recv().is_ok() {}
        report(read(&manager));
        if changes.recv().is_err() {
            return Ok(());
        }
    }
}

/// Unknown without NetworkManager. The flag keeps the bus from starting it.
fn read(manager: &Proxy<'_>) -> Cost {
    manager
        .call_with_flags::<_, _, OwnedValue>(
            "Get",
            MethodFlags::NoAutoStart.into(),
            &(MANAGER, "Metered"),
        )
        .ok()
        .flatten()
        .and_then(|value| u32::try_from(value).ok())
        .map_or(Cost::Unknown, cost)
}

/// `NMMetered`. NetworkManager guesses for a connection without its own setting.
fn cost(metered: u32) -> Cost {
    match metered {
        1 | 3 => Cost::Metered,
        2 | 4 => Cost::Unmetered,
        _ => Cost::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_count_and_unknown_stays_unknown() {
        assert_eq!([1, 3].map(cost), [Cost::Metered; 2]);
        assert_eq!([2, 4].map(cost), [Cost::Unmetered; 2]);
        assert_eq!([0, 5].map(cost), [Cost::Unknown; 2]);
    }
}
