//! Runs the plugin over an established Touch Portal socket.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{channel, Sender};
use std::thread;

use crate::job::build_job;
use crate::log::log;
use crate::protocol::{decode, pair_line, state_line, Incoming, LineBuffer, PLUGIN_ID};
use crate::typer::{run_typer, Command, KeysFactory};

const STOP_ACTION: &str = "message_keypress_stop";

/// Map one decoded line to a command. `None` means nothing to send; `Some(Close)` ends the reader.
fn handle_line(line: &str) -> Option<Command> {
    if line.is_empty() {
        return None;
    }
    match decode(line) {
        Err(e) => {
            log("ERROR", &format!("bad message from Touch Portal: {e}"));
            None
        }
        Ok(Incoming::Action { action_id, data }) => {
            if action_id == STOP_ACTION {
                return Some(Command::Stop);
            }
            match build_job(&action_id, &data) {
                Some(job) => Some(Command::Job(job)),
                None => {
                    log(
                        "WARN",
                        &format!("ignored action {action_id:?}: nothing to do"),
                    );
                    None
                }
            }
        }
        Ok(Incoming::ClosePlugin { plugin_id }) if plugin_id == PLUGIN_ID => {
            Some(Command::Close(0))
        }
        Ok(Incoming::ClosePlugin { .. }) => None,
        Ok(Incoming::Info) => {
            log("DEBUG", "received info from Touch Portal");
            None
        }
        Ok(Incoming::Other) => None,
    }
}

/// Read the socket until it closes; always finishes by sending a `Close`.
fn read_loop(mut stream: TcpStream, tx: Sender<Command>) {
    let mut buffer = LineBuffer::new();
    let mut chunk = [0u8; 4096];
    let code = 'read: loop {
        match stream.read(&mut chunk) {
            Ok(0) => break 0,
            Ok(n) => {
                for line in buffer.push(&chunk[..n]) {
                    match handle_line(&line) {
                        Some(Command::Close(code)) => break 'read code,
                        Some(cmd) => {
                            if tx.send(cmd).is_err() {
                                return;
                            }
                        }
                        None => {}
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                log("ERROR", &format!("socket read failed: {e}"));
                break 1;
            }
        }
    };
    let _ = tx.send(Command::Close(code));
}

/// Pair with Touch Portal and type until it closes the plugin or the socket. Returns the exit code.
pub fn serve<F: KeysFactory>(stream: TcpStream, factory: &mut F) -> i32 {
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(e) => {
            log("ERROR", &format!("could not clone socket: {e}"));
            return 1;
        }
    };
    let reader = match stream.try_clone() {
        Ok(r) => r,
        Err(e) => {
            log("ERROR", &format!("could not clone socket: {e}"));
            return 1;
        }
    };
    if let Err(e) = writer.write_all(pair_line().as_bytes()) {
        log("ERROR", &format!("could not send pair message: {e}"));
        return 1;
    }

    let (tx, rx) = channel();
    let handle = thread::spawn(move || read_loop(reader, tx));

    let mut on_typing = |typing: bool| {
        if let Err(e) = writer.write_all(state_line(typing).as_bytes()) {
            log("ERROR", &format!("could not send state update: {e}"));
        }
    };
    let code = run_typer(&rx, factory, &mut on_typing);

    let _ = stream.shutdown(Shutdown::Both);
    let _ = handle.join();
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Mods;
    use crate::typer::Keys;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    type Log = Arc<Mutex<Vec<String>>>;

    struct FakeKeys(Log);
    impl Keys for FakeKeys {
        fn text(&mut self, s: &str) -> Result<(), String> {
            self.0.lock().unwrap().push(format!("T:{s}"));
            Ok(())
        }
        fn enter(&mut self, mods: Mods) -> Result<(), String> {
            let mask = u32::from(mods.shift) | u32::from(mods.ctrl) << 1 | u32::from(mods.alt) << 2;
            self.0.lock().unwrap().push(format!("E:{mask}"));
            Ok(())
        }
    }

    struct FakeFactory(Log);
    impl KeysFactory for FakeFactory {
        type Keys = FakeKeys;
        fn create(&mut self) -> Result<FakeKeys, String> {
            Ok(FakeKeys(self.0.clone()))
        }
    }

    struct Session {
        server: BufReader<TcpStream>,
        handle: thread::JoinHandle<i32>,
        log: Log,
    }

    impl Session {
        fn start() -> Session {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let log: Log = Arc::default();
            let plugin_log = log.clone();
            let handle = thread::spawn(move || {
                let stream = TcpStream::connect(addr).unwrap();
                serve(stream, &mut FakeFactory(plugin_log))
            });
            let (server, _) = listener.accept().unwrap();
            server
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            Session {
                server: BufReader::new(server),
                handle,
                log,
            }
        }

        fn read_line(&mut self) -> String {
            let mut s = String::new();
            self.server.read_line(&mut s).expect("read line (timeout?)");
            s
        }

        fn send(&mut self, line: &str) {
            let s = self.server.get_mut();
            s.write_all(line.as_bytes()).unwrap();
            s.write_all(b"\n").unwrap();
        }

        fn type_message(&mut self, text: &str) {
            self.send(&format!(
                "{{\"type\":\"action\",\"actionId\":\"message_keypress_type_message\",\
                 \"data\":[{{\"id\":\"message_keypress_data\",\"value\":\"{text}\"}}]}}"
            ));
        }

        fn expect_typed(&mut self) {
            assert_eq!(self.read_line(), state_line(true));
            assert_eq!(self.read_line(), state_line(false));
        }

        fn close(&mut self) {
            self.send(&format!(
                "{{\"type\":\"closePlugin\",\"pluginId\":\"{PLUGIN_ID}\"}}"
            ));
        }
    }

    #[test]
    fn full_session_over_tcp() {
        let mut s = Session::start();
        assert_eq!(s.read_line(), pair_line());
        s.type_message("hi");
        s.expect_typed();
        assert_eq!(*s.log.lock().unwrap(), vec!["T:hi".to_string()]);
        s.close();
        assert_eq!(s.handle.join().unwrap(), 0);
    }

    #[test]
    fn close_for_other_plugin_is_ignored_then_eof_exits_0() {
        let mut s = Session::start();
        assert_eq!(s.read_line(), pair_line());
        s.send("{\"type\":\"closePlugin\",\"pluginId\":\"Other\"}");
        s.send("{\"type\":\"closePlugin\"}");
        s.type_message("still");
        s.expect_typed();
        assert_eq!(*s.log.lock().unwrap(), vec!["T:still".to_string()]);
        drop(s.server);
        assert_eq!(s.handle.join().unwrap(), 0);
    }

    #[test]
    fn garbage_and_unknown_lines_do_not_kill_the_session() {
        let mut s = Session::start();
        assert_eq!(s.read_line(), pair_line());
        s.send("junk");
        s.send("");
        s.send("{\"type\":\"settings\"}");
        s.send("{\"type\":\"info\"}");
        s.send("{\"type\":\"action\",\"actionId\":\"nope\",\"data\":[]}");
        s.type_message("ok");
        s.expect_typed();
        assert_eq!(*s.log.lock().unwrap(), vec!["T:ok".to_string()]);
        s.close();
        assert_eq!(s.handle.join().unwrap(), 0);
    }

    #[test]
    fn stop_action_is_accepted_when_idle() {
        let mut s = Session::start();
        assert_eq!(s.read_line(), pair_line());
        s.send("{\"type\":\"action\",\"actionId\":\"message_keypress_stop\",\"data\":[]}");
        s.type_message("after");
        s.expect_typed();
        s.close();
        assert_eq!(s.handle.join().unwrap(), 0);
    }
}
