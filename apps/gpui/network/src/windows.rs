//! The connection cost of the profile that Windows uses for the internet.

use crate::Cost;
use std::sync::mpsc;
use std::thread;
use windows::Networking::Connectivity::{
    NetworkCostType, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::core::Result;

pub fn watch(report: impl Fn(Cost) + Send + 'static) {
    let _ = thread::Builder::new()
        .name("podlist-network-cost".into())
        .spawn(move || {
            let (changed, changes) = mpsc::channel();
            // Before the first read, so that no change falls between them.
            let handler = NetworkStatusChangedEventHandler::new(move |_| {
                let _ = changed.send(());
                Ok(())
            });
            if NetworkInformation::NetworkStatusChanged(&handler).is_ok() {
                loop {
                    report(read().unwrap_or(Cost::Unknown));
                    if changes.recv().is_err() {
                        break;
                    }
                }
            }
            // Without notifications an earlier answer could be wrong by now.
            report(Cost::Unknown);
        });
}

/// An error when there is no connection.
fn read() -> Result<Cost> {
    let connection = NetworkInformation::GetInternetConnectionProfile()?.GetConnectionCost()?;
    let limited = connection.Roaming()?
        || connection.OverDataLimit()?
        || connection.ApproachingDataLimit()?
        || connection.BackgroundDataUsageRestricted().unwrap_or(false);
    Ok(cost(connection.NetworkCostType()?, limited))
}

fn cost(kind: NetworkCostType, limited: bool) -> Cost {
    match kind {
        _ if limited => Cost::Metered,
        NetworkCostType::Unrestricted => Cost::Unmetered,
        NetworkCostType::Fixed | NetworkCostType::Variable => Cost::Metered,
        _ => Cost::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unrestricted_connection_is_unmetered() {
        assert_eq!(cost(NetworkCostType::Unrestricted, false), Cost::Unmetered);
        assert_eq!(cost(NetworkCostType::Unrestricted, true), Cost::Metered);
        assert_eq!(cost(NetworkCostType::Fixed, false), Cost::Metered);
        assert_eq!(cost(NetworkCostType::Variable, false), Cost::Metered);
        assert_eq!(cost(NetworkCostType::Unknown, false), Cost::Unknown);
    }
}
