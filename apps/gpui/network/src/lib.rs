//! Whether the connection this computer uses costs money or has a limited allowance,
//! as the system reports it. Only reads. Never changes a network setting, starts a
//! network service or makes a request.

use std::sync::{Mutex, PoisonError};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
// Its test needs no NetworkManager, so a Mac runs it too.
#[cfg(all(test, target_os = "macos"))]
#[allow(dead_code)]
mod linux;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Paid by use, limited, or the user asked for less data on it.
    Metered,
    Unmetered,
    /// There is no connection, or the system can't tell.
    Unknown,
}

impl Cost {
    /// The `networkCost` value of the session protocol.
    pub fn name(self) -> &'static str {
        match self {
            Self::Metered => "metered",
            Self::Unmetered => "unmetered",
            Self::Unknown => "unknown",
        }
    }
}

/// Calls `report` with the current cost and again on every change, for the life of the
/// process. Returns at once. `report` runs on a background thread. On a system without
/// a cost signal it is never called.
pub fn watch(report: impl Fn(Cost) + Send + 'static) {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    platform::watch(changes(report));
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    drop(changes(report));
}

/// Systems also notify about changes that leave the cost as it was.
fn changes(report: impl Fn(Cost) + Send + 'static) -> impl Fn(Cost) + Send + 'static {
    let last = Mutex::new(None);
    move |cost| {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.replace(cost) != Some(cost) {
            report(cost);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn only_changes_are_reported() {
        let (tx, rx) = mpsc::channel();
        let report = changes(move |cost| tx.send(cost).unwrap());
        for cost in [
            Cost::Unknown,
            Cost::Unmetered,
            Cost::Unmetered,
            Cost::Metered,
            Cost::Metered,
            Cost::Unmetered,
        ] {
            report(cost);
        }
        drop(report);
        assert_eq!(
            rx.iter().collect::<Vec<_>>(),
            [
                Cost::Unknown,
                Cost::Unmetered,
                Cost::Metered,
                Cost::Unmetered
            ]
        );
    }

    /// Reads this computer's connection and changes nothing. Which cost it has is up to
    /// the computer, and a Linux system without NetworkManager says at once that it
    /// doesn't know.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    #[test]
    fn the_system_reports_the_current_cost() {
        let (tx, rx) = mpsc::channel();
        watch(move |cost| {
            let _ = tx.send(cost);
        });
        let cost = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        println!("This computer's connection: {}", cost.name());
    }
}
