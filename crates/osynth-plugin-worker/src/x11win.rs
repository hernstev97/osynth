//! Ein schlichtes X11-Fenster als Elternfenster für Plugin-Oberflächen.
//! Fremde Plugins betten sich unter Linux praktisch nur in X11-Fenster ein; unter Plasma
//! läuft das über XWayland. Die OSYNTH-Oberfläche selbst bleibt reines Wayland.
use std::os::fd::AsRawFd;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// Fenster mit `_NET_WM_STATE_ABOVE` anlegen (über allen Fenstern). Nur, wenn der Host kein
/// KWin-Skript laden konnte, das die Plugin-Fenster gezielt über OSYNTH hält.
pub static UEBER_ALLEM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct X11Window {
    pub conn: RustConnection,
    pub window: u32,
    wm_delete: u32,
    pub closed: bool,
    resizable: bool,
}

impl X11Window {
    /// `resizable = false`: feste Größe melden (das Plugin bestimmt sie, z. B. über `resizeView`).
    pub fn new(title: &str, w: u16, h: u16, resizable: bool) -> Result<Self, String> {
        let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("X11-Verbindung (XWayland): {e}"))?;
        let screen = &conn.setup().roots[screen_num];
        let window = conn.generate_id().map_err(|e| e.to_string())?;
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            screen.root,
            0,
            0,
            w.max(1),
            h.max(1),
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().background_pixel(screen.black_pixel).event_mask(EventMask::STRUCTURE_NOTIFY),
        )
        .map_err(|e| e.to_string())?;
        let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom).unwrap_or(0);
        let wm_protocols = atom("WM_PROTOCOLS");
        let wm_delete = atom("WM_DELETE_WINDOW");
        let net_wm_name = atom("_NET_WM_NAME");
        let utf8 = atom("UTF8_STRING");
        conn.change_property32(PropMode::REPLACE, window, wm_protocols, AtomEnum::ATOM, &[wm_delete]).ok();
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()).ok();
        conn.change_property8(PropMode::REPLACE, window, net_wm_name, utf8, title.as_bytes()).ok();
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"osynth-plugin\0OSYNTH Plugin\0").ok();
        if !resizable {
            set_fixed_size(&conn, window, w as u32, h as u32);
        }
        // Dialog-Typ: KWin lässt es schweben (kein Kacheln), wie ein Werkzeugfenster neben OSYNTH
        let wtype = atom("_NET_WM_WINDOW_TYPE");
        let dialog = atom("_NET_WM_WINDOW_TYPE_DIALOG");
        let normal = atom("_NET_WM_WINDOW_TYPE_NORMAL");
        if wtype != 0 && dialog != 0 {
            conn.change_property32(PropMode::REPLACE, window, wtype, AtomEnum::ATOM, &[dialog, normal]).ok();
        }
        if UEBER_ALLEM.load(std::sync::atomic::Ordering::Relaxed) {
            // vor dem Abbilden gesetzt, gilt als Anfangszustand (EWMH)
            let state = atom("_NET_WM_STATE");
            let above = atom("_NET_WM_STATE_ABOVE");
            if state != 0 && above != 0 {
                conn.change_property32(PropMode::REPLACE, window, state, AtomEnum::ATOM, &[above]).ok();
            }
        }
        conn.map_window(window).map_err(|e| e.to_string())?;
        conn.flush().map_err(|e| e.to_string())?;
        Ok(Self { conn, window, wm_delete, closed: false, resizable })
    }

    pub fn fd(&self) -> i32 {
        self.conn.stream().as_raw_fd()
    }

    /// Nach vorn holen (Fenster ist schon offen und der Nutzer öffnet es noch einmal).
    pub fn raise(&self) {
        let _ = self.conn.map_window(self.window);
        let _ = self.conn.configure_window(self.window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = self.conn.flush();
    }

    pub fn resize(&self, w: u32, h: u32) {
        if !self.resizable {
            set_fixed_size(&self.conn, self.window, w, h);
        }
        let _ = self.conn.configure_window(self.window, &ConfigureWindowAux::new().width(w).height(h));
        let _ = self.conn.flush();
    }

    /// Ereignisse abholen. Gibt neue Größe zurück, falls sich das Fenster geändert hat.
    pub fn pump(&mut self) -> Option<(u32, u32)> {
        let mut size = None;
        while let Ok(Some(ev)) = self.conn.poll_for_event() {
            match ev {
                Event::ConfigureNotify(c) if c.window == self.window => size = Some((c.width as u32, c.height as u32)),
                Event::ClientMessage(m) if m.data.as_data32()[0] == self.wm_delete => self.closed = true,
                _ => {}
            }
        }
        size
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

/// Feste Größe melden (WM_NORMAL_HINTS min = max). So lassen Fenstermanager und Tiling-Skripte
/// das Plugin-Fenster in seiner Größe, statt es aufzuziehen.
fn set_fixed_size(conn: &RustConnection, window: u32, w: u32, h: u32) {
    // Felder: flags, pad×4, min_w, min_h, max_w, max_h, inc×2, aspect×4, base×2, gravity
    let flags: u32 = (1 << 4) | (1 << 5); // PMinSize | PMaxSize
    let data: [u32; 18] = [flags, 0, 0, 0, 0, w, h, w, h, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let _ = conn.change_property32(PropMode::REPLACE, window, AtomEnum::WM_NORMAL_HINTS, AtomEnum::WM_SIZE_HINTS, &data);
}
