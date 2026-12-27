//! NetworkManager's `Metered` property on the system bus.

use crate::Cost;
use futures_lite::{StreamExt, future, stream};
use std::thread;
use zbus::proxy::{self, CacheProperties, MethodFlags, Proxy};
use zbus::{Connection, OwnedVariant, block_on};

const MANAGER: &str = "org.freedesktop.NetworkManager";

pub fn watch(report: impl Fn(Cost) + Send + 'static) {
    let _ = thread::Builder::new()
        .name("podlist-network-cost".into())
        .spawn(move || {
            let _ = block_on(async { follow(&Connection::system().await?, &report).await });
            // No system bus, or it went away.
            report(Cost::Unknown);
        });
}

/// Until `bus` is gone.
async fn follow(bus: &Connection, report: &impl Fn(Cost)) -> zbus::Result<()> {
    let manager: Proxy<'static> = proxy::Builder::new(bus)
        .destination(MANAGER)
        .path("/org/freedesktop/NetworkManager")
        .interface("org.freedesktop.DBus.Properties")
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    // Before the first read, so that no change falls between them.
    let properties = manager.receive_signal("PropertiesChanged").await?;
    let owners = manager.receive_owner_changed().await?;
    let mut changes = stream::or(properties.map(drop), owners.map(drop));
    loop {
        report(read(&manager).await);
        if changes.next().await.is_none() {
            return Ok(());
        }
        // One read for a burst of changes.
        while let Some(change) = future::poll_once(changes.next()).await {
            if change.is_none() {
                return Ok(());
            }
        }
    }
}

/// Unknown without NetworkManager. The flag keeps the bus from starting it.
async fn read(manager: &Proxy<'_>) -> Cost {
    manager
        .call_with_flags::<_, _, OwnedVariant>(
            "Get",
            MethodFlags::NO_AUTO_START,
            &(MANAGER, "Metered"),
        )
        .await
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
    use std::sync::mpsc;
    use std::time::Duration;
    use zbus::connection::Builder;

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
            block_on(async {
                let bus = Builder::unix_stream(ours).p2p().build().await?;
                follow(&bus, &|cost| {
                    let _ = tx.send(cost);
                })
                .await
            })
        });
        let manager = block_on(
            Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .p2p()
                .serve_at(PATH, NetworkManager(4))
                .build(),
        )
        .unwrap();
        let next = || costs.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(next(), Cost::Unmetered);
        let served =
            block_on(manager.object_server().interface::<_, NetworkManager>(PATH)).unwrap();
        for (metered, cost) in [
            (1, Cost::Metered),
            (2, Cost::Unmetered),
            (0, Cost::Unknown),
            (3, Cost::Metered),
        ] {
            block_on(async {
                served.get_mut().await.0 = metered;
                let manager = served.get().await;
                manager.metered_changed(served.signal_emitter()).await
            })
            .unwrap();
            assert_eq!(next(), cost);
        }
        drop(served);
        block_on(manager.close()).unwrap();
        follower.join().unwrap().unwrap();
    }

    #[test]
    fn guesses_count_and_unknown_stays_unknown() {
        assert_eq!([1, 3].map(cost), [Cost::Metered; 2]);
        assert_eq!([2, 4].map(cost), [Cost::Unmetered; 2]);
        assert_eq!([0, 5].map(cost), [Cost::Unknown; 2]);
    }
}
