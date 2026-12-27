//! Ends a connection that another thread waits on.
//!
//! A crate of its own because Windows needs one unsafe call for this, which `podlist-core`
//! forbids.

use std::net::{Shutdown, TcpStream};

/// Ends the connection. Reads and writes on `socket` or a clone of it fail or report the end
/// at once, on every thread, including those that already wait.
pub fn end(socket: &TcpStream) {
    // First, so that nothing can start to wait after the cancel. An error means that it
    // ended already.
    let _ = socket.shutdown(Shutdown::Both);
    #[cfg(windows)]
    cancel(socket);
}

/// Windows leaves a read that already waits alone when its socket is shut down.
#[cfg(windows)]
fn cancel(socket: &TcpStream) {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::IO::CancelIoEx;

    // SAFETY: `socket` keeps the handle open during the call, and a null OVERLAPPED asks for
    // everything pending on it. The threads that started that I/O still wait for it to end, so
    // their buffers outlive it. It fails when nothing was pending, which is fine.
    unsafe {
        CancelIoEx(socket.as_raw_socket() as HANDLE, std::ptr::null());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    /// Much longer than it takes, and much shorter than what would end it otherwise.
    const SOON: Duration = Duration::from_secs(5);
    const TIMEOUT: Duration = Duration::from_secs(60);

    /// Whether `wait` returns soon after the connection ends. The host takes nothing in and
    /// says nothing.
    fn ends(wait: impl FnOnce(&TcpStream) + Send + 'static, through_clone: bool) -> bool {
        let host = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(host.local_addr().unwrap()).unwrap();
        let _silent = host.accept().unwrap();
        socket.set_read_timeout(Some(TIMEOUT)).unwrap();
        socket.set_write_timeout(Some(TIMEOUT)).unwrap();
        let ending = socket.try_clone().unwrap();
        let (done, waited) = channel();
        thread::scope(|scope| {
            let socket = &socket;
            scope.spawn(move || {
                wait(socket);
                let _ = done.send(());
            });
            // It has to be waiting by now, or this shows nothing.
            assert!(waited.recv_timeout(Duration::from_millis(500)).is_err());
            end(if through_clone { &ending } else { socket });
            waited.recv_timeout(SOON).is_ok()
        })
    }

    fn read(mut socket: &TcpStream) {
        let _ = socket.read(&mut [0; 16]);
    }

    /// Until the host's buffers are full, and then on.
    fn write(mut socket: &TcpStream) {
        while socket.write_all(&[0; 64 * 1024]).is_ok() {}
    }

    #[test]
    fn a_waiting_read_ends() {
        assert!(ends(read, false));
        assert!(ends(read, true));
    }

    #[test]
    fn a_waiting_write_ends() {
        assert!(ends(write, false));
        assert!(ends(write, true));
    }

    #[test]
    fn a_later_read_ends_too() {
        let host = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut socket = TcpStream::connect(host.local_addr().unwrap()).unwrap();
        let _silent = host.accept().unwrap();
        socket.set_read_timeout(Some(SOON)).unwrap();
        end(&socket);
        end(&socket);
        let start = std::time::Instant::now();
        let _ = socket.read(&mut [0; 16]);
        assert!(start.elapsed() < SOON);
    }
}
