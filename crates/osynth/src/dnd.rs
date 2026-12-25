//! Drag & Drop von Dateien aus dem Dateimanager unter Wayland.
//!
//! winit 0.30 kennt unter Wayland kein Drag & Drop. Darum hängt sich dieses Modul mit
//! einer eigenen Ereignis-Warteschlange an dieselbe Wayland-Verbindung (libwayland,
//! `from_foreign_display`), holt sich `wl_data_device` für den Sitz und nimmt
//! `text/uri-list` an. Läuft in einem eigenen Thread; die Oberfläche bekommt Ereignisse
//! über einen Kanal. Keine X11-Abhängigkeit.
use eframe::egui::{self, Pos2, pos2};
use std::io::Read;
use std::os::fd::{AsFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};

const URI_LISTE: &str = "text/uri-list";
/// Obergrenze beim Lesen aus der Wayland-DnD-Pipe (1 MiB) gegen OOM-DoS.
const MAX_DND_BYTES: u64 = 1024 * 1024;

#[inline]
fn hex_wert(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DndEreignis {
    /// Dateien werden über dem Fenster gezogen (Position in logischen Punkten)
    Ueber(Pos2),
    Weg,
    Abgelegt(Vec<PathBuf>, Pos2),
}

/// `text/uri-list` → Pfade (nur `file://`, Prozentkodierung aufgelöst).
pub fn uri_liste(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("file://"))
        .map(|rest| {
            // „file://host/pfad“: Host überspringen
            let pfad = if rest.starts_with('/') { rest } else { rest.find('/').map(|i| &rest[i..]).unwrap_or(rest) };
            let mut bytes = Vec::new();
            let b = pfad.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len()
                    && let (Some(hi), Some(lo)) = (hex_wert(b[i + 1]), hex_wert(b[i + 2]))
                {
                    bytes.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
                bytes.push(b[i]);
                i += 1;
            }
            PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&bytes))
        })
        .collect()
}

struct Zustand {
    conn: Connection,
    seat: Option<WlSeat>,
    manager: Option<WlDataDeviceManager>,
    geraet: Option<WlDataDevice>,
    angebot: Option<WlDataOffer>,
    pos: Pos2,
    tx: Sender<DndEreignis>,
    ctx: egui::Context,
}

impl Zustand {
    fn senden(&self, e: DndEreignis) {
        let _ = self.tx.send(e);
        self.ctx.request_repaint();
    }
    fn geraet_anlegen(&mut self, qh: &QueueHandle<Self>) {
        if self.geraet.is_none()
            && let (Some(s), Some(m)) = (&self.seat, &self.manager)
        {
            self.geraet = Some(m.get_data_device(s, qh, ()));
        }
    }
    fn in_punkten(&self, x: f64, y: f64) -> Pos2 {
        let zoom = self.ctx.zoom_factor();
        pos2(x as f32 / zoom, y as f32 / zoom)
    }
}

impl Dispatch<WlRegistry, ()> for Zustand {
    fn event(st: &mut Self, reg: &WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = ev {
            match interface.as_str() {
                "wl_seat" if st.seat.is_none() => st.seat = Some(reg.bind::<WlSeat, _, _>(name, version.min(5), qh, ())),
                "wl_data_device_manager" if st.manager.is_none() => st.manager = Some(reg.bind::<WlDataDeviceManager, _, _>(name, version.min(3), qh, ())),
                _ => {}
            }
            st.geraet_anlegen(qh);
        }
    }
}

impl Dispatch<WlSeat, ()> for Zustand {
    fn event(_: &mut Self, _: &WlSeat, _: wayland_client::protocol::wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlDataDeviceManager, ()> for Zustand {
    fn event(_: &mut Self, _: &WlDataDeviceManager, _: wayland_client::protocol::wl_data_device_manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlDataOffer, Mutex<Vec<String>>> for Zustand {
    fn event(_: &mut Self, _: &WlDataOffer, ev: wl_data_offer::Event, data: &Mutex<Vec<String>>, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_data_offer::Event::Offer { mime_type } = ev {
            data.lock().unwrap_or_else(|e| e.into_inner()).push(mime_type);
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Zustand {
    fn event(st: &mut Self, _: &WlDataDevice, ev: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            wl_data_device::Event::Enter { serial, x, y, id, .. } => {
                if let Some(alt) = st.angebot.take() {
                    alt.destroy();
                }
                let Some(o) = id else { return };
                let hat_dateien = o.data::<Mutex<Vec<String>>>().is_some_and(|m| m.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|t| t == URI_LISTE));
                if hat_dateien {
                    o.accept(serial, Some(URI_LISTE.into()));
                    if o.version() >= 3 {
                        o.set_actions(DndAction::Copy, DndAction::Copy);
                    }
                    st.pos = st.in_punkten(x, y);
                    st.senden(DndEreignis::Ueber(st.pos));
                    st.angebot = Some(o);
                } else {
                    o.accept(serial, None);
                    o.destroy();
                }
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if st.angebot.is_some() {
                    st.pos = st.in_punkten(x, y);
                    st.senden(DndEreignis::Ueber(st.pos));
                }
            }
            wl_data_device::Event::Leave => {
                if let Some(o) = st.angebot.take() {
                    o.destroy();
                }
                st.senden(DndEreignis::Weg);
            }
            wl_data_device::Event::Drop => {
                let Some(o) = st.angebot.take() else { return };
                let pfade = lesen(&st.conn, &o).unwrap_or_default();
                if o.version() >= 3 {
                    o.finish();
                }
                o.destroy();
                st.senden(if pfade.is_empty() { DndEreignis::Weg } else { DndEreignis::Abgelegt(pfade, st.pos) });
            }
            // Zwischenablage gehört nicht hierher
            wl_data_device::Event::Selection { id: Some(o) } => o.destroy(),
            _ => {}
        }
    }

    event_created_child!(Zustand, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Mutex::new(Vec::new())),
    ]);
}

fn lesen_aus(r: impl Read) -> Option<Vec<PathBuf>> {
    let mut text = String::new();
    r.take(MAX_DND_BYTES).read_to_string(&mut text).ok()?;
    Some(uri_liste(&text))
}

fn lesen(conn: &Connection, o: &WlDataOffer) -> Option<Vec<PathBuf>> {
    let mut fds = [0i32; 2];
    // SAFETY: pipe2 schreibt zwei gültige Deskriptoren in `fds`
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return None;
    }
    // SAFETY: frisch erzeugt, gehören jetzt uns
    let (lesen, schreiben): (OwnedFd, OwnedFd) = unsafe { (std::os::fd::FromRawFd::from_raw_fd(fds[0]), std::os::fd::FromRawFd::from_raw_fd(fds[1])) };
    o.receive(URI_LISTE.into(), schreiben.as_fd());
    conn.flush().ok()?;
    drop(schreiben);
    let f = std::fs::File::from(lesen);
    lesen_aus(f)
}

/// Startet den DnD-Empfang auf der Wayland-Verbindung des Fensters.
///
/// # Safety
/// `display` muss ein gültiger `wl_display*` sein, der so lange lebt wie das Programm
/// (das Hauptfenster von eframe).
pub unsafe fn starten(display: *mut std::ffi::c_void, ctx: egui::Context) -> Result<Receiver<DndEreignis>, String> {
    // SAFETY: laut Aufrufer gültig
    let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(display.cast()) };
    let conn = Connection::from_backend(backend);
    let (tx, rx) = channel();
    let mut queue = conn.new_event_queue::<Zustand>();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut st = Zustand { conn: conn.clone(), seat: None, manager: None, geraet: None, angebot: None, pos: Pos2::ZERO, tx, ctx };
    queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    if st.geraet.is_none() {
        return Err("kein wl_data_device_manager".into());
    }
    std::thread::Builder::new()
        .name("osynth-dnd".into())
        .spawn(move || {
            loop {
                if queue.blocking_dispatch(&mut st).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris() {
        let t = "file:///home/s/Musik/Kick%20128.wav\r\n# Kommentar\r\nfile://rechner/tmp/a.wav\r\nhttps://x/y\r\n";
        assert_eq!(uri_liste(t), vec![PathBuf::from("/home/s/Musik/Kick 128.wav"), PathBuf::from("/tmp/a.wav")]);
        assert_eq!(uri_liste("file:///a/%C3%A4.wav"), vec![PathBuf::from("/a/ä.wav")]);
        assert_eq!(uri_liste("file:///tmp/%aä.wav"), vec![PathBuf::from("/tmp/%aä.wav")]);
        assert_eq!(uri_liste("file:///tmp/%€.wav"), vec![PathBuf::from("/tmp/%€.wav")]);
        assert_eq!(uri_liste("file:///tmp/%+1.wav"), vec![PathBuf::from("/tmp/%+1.wav")]);
    }

    #[test]
    fn lesen_begrenzt_auf_ein_mib() {
        // Endloser Strom wird nach MAX_DND_BYTES sauber beendet (kein OOM / Hänger)
        let aus = lesen_aus(std::io::repeat(b'a'));
        assert_eq!(aus, Some(Vec::new()));
        // Normale URI-Liste funktioniert weiter
        let ok = lesen_aus(std::io::Cursor::new(b"file:///tmp/Kick%201.wav\n"));
        assert_eq!(ok, Some(vec![PathBuf::from("/tmp/Kick 1.wav")]));
    }
}
