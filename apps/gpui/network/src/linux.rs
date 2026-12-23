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
            let _ = Connection::system().and_then(|bus| follow(&bus, &report));
            // No system bus, or it went away.
            report(Cost::Unknown);
        });
}

/// Until `bus` is gone.
fn follow(bus: &Connection, report: &impl Fn(Cost)) -> zbus::Result<()> {
    let manager: Proxy<'static> = proxy::Builder::new(bus)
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
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;
    use zbus::block_on;
    use zbus::blocking::connection::Builder;

    struct NetworkManager(u32);

    #[zbus::interface(name = "org.freedesktop.NetworkManager")]
    impl NetworkManager {
        #[zbus(property)]
        fn metered(&self) -> u32 {
            self.0
        }
    }

    /// A stand-in for NetworkManager at the other end of a socket, so no system bus or
    /// network setting is involved. A real bus also announces restarts, which this can't.
    #[test]
    fn changes_are_followed_until_the_bus_is_gone() {
        const PATH: &str = "/org/freedesktop/NetworkManager";
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (tx, costs) = mpsc::channel();
        let follower = thread::spawn(move || {
            let bus = Builder::async_io_unix_stream(ours).p2p().build()?;
            follow(&bus, &|cost| {
                let _ = tx.send(cost);
            })
        });
        let manager = Builder::async_io_unix_stream(theirs)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(PATH, NetworkManager(4))
            .unwrap()
            .build()
            .unwrap();
        let next = || costs.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(next(), Cost::Unmetered);
        let served = manager
            .object_server()
            .interface::<_, NetworkManager>(PATH)
            .unwrap();
        for (metered, cost) in [
            (1, Cost::Metered),
            (2, Cost::Unmetered),
            (0, Cost::Unknown),
            (3, Cost::Metered),
        ] {
            served.get_mut().0 = metered;
            block_on(served.get().metered_changed(served.signal_emitter())).unwrap();
            assert_eq!(next(), cost);
        }
        drop(served);
        manager.close().unwrap();
        follower.join().unwrap().unwrap();
    }

    #[test]
    fn guesses_count_and_unknown_stays_unknown() {
        assert_eq!([1, 3].map(cost), [Cost::Metered; 2]);
        assert_eq!([2, 4].map(cost), [Cost::Unmetered; 2]);
        assert_eq!([0, 5].map(cost), [Cost::Unknown; 2]);
    }
}
