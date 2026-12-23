//! `NWPathMonitor` through Network.framework's C interface.

use crate::Cost;
use block2::{Block, RcBlock};
use dispatch2::{DispatchQueue, DispatchRetained};
use std::ffi::{c_int, c_void};

type Path = *mut c_void;
type Monitor = *mut c_void;

const SATISFIED: c_int = 1;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_path_monitor_create() -> Monitor;
    fn nw_path_monitor_set_queue(monitor: Monitor, queue: &DispatchQueue);
    fn nw_path_monitor_set_update_handler(monitor: Monitor, handler: &Block<dyn Fn(Path)>);
    fn nw_path_monitor_start(monitor: Monitor);
    fn nw_path_get_status(path: Path) -> c_int;
    fn nw_path_is_expensive(path: Path) -> bool;
    fn nw_path_is_constrained(path: Path) -> bool;
}

/// Expensive is cellular or a Personal Hotspot. Constrained is Low Data Mode.
fn cost(status: c_int, expensive: bool, constrained: bool) -> Cost {
    if status != SATISFIED {
        Cost::Unknown
    } else if expensive || constrained {
        Cost::Metered
    } else {
        Cost::Unmetered
    }
}

pub fn watch(report: impl Fn(Cost) + Send + 'static) {
    let queue = DispatchQueue::new("app.podlist.network-cost", None);
    let handler = RcBlock::new(move |path: Path| {
        // SAFETY: the monitor passes a path that is valid during this call.
        report(unsafe {
            cost(
                nw_path_get_status(path),
                nw_path_is_expensive(path),
                nw_path_is_constrained(path),
            )
        });
    });
    // SAFETY: the functions and their order are those of path_monitor.h. The monitor
    // copies the handler and calls it only on this serial queue, and `report` is Send
    // and 'static. Neither the monitor nor the queue is ever released.
    unsafe {
        let monitor = nw_path_monitor_create();
        if monitor.is_null() {
            return;
        }
        nw_path_monitor_set_queue(monitor, &queue);
        nw_path_monitor_set_update_handler(monitor, &handler);
        nw_path_monitor_start(monitor);
    }
    let _ = DispatchRetained::into_raw(queue);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotspots_and_low_data_mode_are_metered() {
        assert_eq!(cost(SATISFIED, false, false), Cost::Unmetered);
        assert_eq!(cost(SATISFIED, true, false), Cost::Metered);
        assert_eq!(cost(SATISFIED, false, true), Cost::Metered);
        // Invalid, unsatisfied and satisfiable.
        for status in [0, 2, 3] {
            assert_eq!(cost(status, false, false), Cost::Unknown);
        }
    }
}
