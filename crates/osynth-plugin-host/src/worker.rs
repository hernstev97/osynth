//! Plugin-Prozess starten, steuern, beenden (übernommen aus osynth-engine-probe).
use osynth_ipc::{Reply, Request, Shm};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginSpec {
    /// clap | vst3 | echo
    pub format: String,
    pub path: String,
    pub id: Option<String>,
    pub label: String,
}

impl PluginSpec {
    pub fn serum() -> Self {
        let home = std::env::var("HOME").unwrap();
        Self { format: "vst3".into(), path: format!("{home}/.vst3/Serum2.vst3"), id: None, label: "Serum 2 (VST3)".into() }
    }
    pub fn dragonfly_hall() -> Self {
        let home = std::env::var("HOME").unwrap();
        Self { format: "clap".into(), path: format!("{home}/.clap/DragonflyHallReverb.clap"), id: None, label: "Dragonfly Hall Reverb (CLAP)".into() }
    }
    pub fn spectral_shift() -> Self {
        let home = std::env::var("HOME").unwrap();
        Self { format: "clap".into(), path: format!("{home}/.clap/Spectral Shift.clap"), id: None, label: "Spectral Shift (CLAP)".into() }
    }
    pub fn echo(load_ns: u64) -> Self {
        Self { format: "echo".into(), path: String::new(), id: Some(load_ns.to_string()), label: format!("Echo ohne Plugin (Last {} µs)", load_ns / 1000) }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "serum" => Self::serum(),
            "dragonfly" => Self::dragonfly_hall(),
            "spectral" => Self::spectral_shift(),
            "proq4" => {
                let home = std::env::var("HOME").unwrap();
                Self { format: "vst3".into(), path: format!("{home}/.vst3/yabridge/FabFilter Pro-Q 4.vst3"), id: None, label: "FabFilter Pro-Q 4 (VST3 über yabridge/Wine)".into() }
            }
            x if x.starts_with("echo") => Self::echo(x.trim_start_matches("echo").trim_start_matches(':').parse::<u64>().unwrap_or(0) * 1000),
            other => panic!("unbekanntes Plugin {other}"),
        }
    }
}

/// Ein laufender Plugin-Prozess.
pub struct Worker {
    pub spec: PluginSpec,
    pub shm: Arc<Shm>,
    pub child: Child,
    pub pidfd: OwnedFd,
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

/// Pfad des Plugin-Prozesses: `OSYNTH_PLUGIN_WORKER`, sonst neben dem laufenden Programm
/// (bei Tests und Beispielen eine Ebene darüber).
pub fn worker_binary() -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("OSYNTH_PLUGIN_WORKER") {
        return p.into();
    }
    // Neben dem Programm, sonst in einem übergeordneten Ordner: Testprogramme liegen seit
    // Cargo 1.9x unter `target/<profil>/build/<paket>/<hash>/out/` bzw. `target/<profil>/deps/`,
    // der Worker unter `target/<profil>/`.
    let exe = std::env::current_exe().unwrap();
    let neben = exe.parent().unwrap().join("osynth-plugin-worker");
    exe.ancestors()
        .skip(1)
        .take(6)
        .map(|d| d.join("osynth-plugin-worker"))
        .find(|p| p.is_file())
        .unwrap_or(neben)
}

fn spec_pruefen(spec: &PluginSpec) -> Result<(), String> {
    if !matches!(spec.format.as_str(), "clap" | "vst3" | "echo") {
        return Err(format!("Ungültiges Plugin-Format für Worker: {:?}", spec.format));
    }
    if spec.path.contains('\0') {
        return Err("Ungültiger Plugin-Pfad für Worker: enthält NUL-Byte".into());
    }
    if spec.format != "echo" && spec.path.is_empty() {
        return Err("Ungültiger Plugin-Pfad für Worker: leer".into());
    }
    if let Some(id) = &spec.id
        && id.contains('\0')
    {
        return Err("Ungültige Plugin-ID für Worker: enthält NUL-Byte".into());
    }
    Ok(())
}

impl Worker {
    pub fn spawn(spec: &PluginSpec, sample_rate: u32) -> Result<Self, String> {
        Self::spawn_mit_vorrat(spec, sample_rate, osynth_ipc::NEBEN_VORRAT_STANDARD)
    }

    /// Wie [`Worker::spawn`], aber mit wählbarer Kanalzahl im gemeinsamen Neben-Bus-Vorrat
    /// (z. B. [`osynth_ipc::NEBEN_VORRAT_INSTRUMENT`] für Multi-Out-Instrumente, OSY-34).
    pub fn spawn_mit_vorrat(spec: &PluginSpec, sample_rate: u32, vorrat: usize) -> Result<Self, String> {
        spec_pruefen(spec)?;
        let shm = Arc::new(Shm::create_mit_vorrat(&format!("osynth-{}", spec.label), sample_rate, vorrat).map_err(|e| e.to_string())?);
        let (ours, theirs) = UnixStream::pair().map_err(|e| e.to_string())?;
        let shm_fd = shm.raw_fd();
        let sock_fd = theirs.as_raw_fd();
        let mut cmd = Command::new(worker_binary());
        cmd.arg(&spec.format).arg(&spec.path);
        if let Some(id) = &spec.id {
            cmd.arg(id);
        }
        unsafe {
            cmd.pre_exec(move || {
                // geerbte Deskriptoren an feste Nummern legen (dup2 löscht CLOEXEC)
                // erst auf hohe Nummern kopieren, damit sich 3/4 nicht überschneiden
                let a = libc::fcntl(shm_fd, libc::F_DUPFD, 100);
                let b = libc::fcntl(sock_fd, libc::F_DUPFD, 100);
                if a < 0 || b < 0 || libc::dup2(a, 3) < 0 || libc::dup2(b, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::close(a);
                libc::close(b);
                // Plugin-Prozess stirbt mit, falls die Engine stirbt
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let child = cmd.spawn().map_err(|e| format!("Start {}: {e}", worker_binary().display()))?;
        drop(theirs);
        let mut child = child;
        // Ab hier läuft ein Prozess: jeder Fehler muss ihn beenden und einsammeln.
        let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id() as libc::pid_t, 0) } as i32;
        if pidfd < 0 {
            let e = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("pidfd_open: {e}"));
        }
        let pidfd = unsafe { OwnedFd::from_raw_fd(pidfd) };
        ours.set_read_timeout(Some(Duration::from_secs(10))).ok();
        ours.set_write_timeout(Some(Duration::from_secs(10))).ok();
        let reader = match ours.try_clone() {
            Ok(r) => r,
            Err(e) => {
                let _ = pidfd_sigkill(&pidfd);
                let _ = child.wait();
                return Err(format!("Steuerkanal: {e}"));
            }
        };
        let mut w = Self { spec: spec.clone(), shm, child, pidfd, reader: BufReader::new(reader), writer: ours };
        // warten, bis der Audio-Thread im Worker läuft (Wine braucht beim ersten Mal ~8 s)
        let t0 = Instant::now();
        while w.shm.header().ready.load(Ordering::Acquire) == 0 {
            if !w.is_alive() {
                let status = w.child.try_wait().ok().flatten();
                if status.and_then(|s| s.code()) == Some(osynth_ipc::EXIT_LAYOUT) {
                    return Err(format!("{}: {}", spec.label, osynth_ipc::LAYOUT_FEHLER));
                }
                let code = status.map(|s| s.to_string()).unwrap_or_default();
                return Err(format!("{} beim Laden beendet ({code})", spec.label));
            }
            if t0.elapsed() > Duration::from_secs(60) {
                w.kill();
                return Err("Zeitüberschreitung beim Laden (60 s)".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(w)
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Maximale Antwortgröße auf dem Steuer-Socket (64 MiB): schützt vor OOM bei korruptem Worker.
    const MAX_REPLY_BYTES: usize = 64 * 1024 * 1024;
    const STANDARD_FRIST: Duration = Duration::from_secs(10);

    /// Anfrage mit eigener Frist (Senden und Antwort müssen bis dahin da sein, sonst Fehler, W5).
    pub fn request_frist(&mut self, r: &Request, frist: Duration) -> Result<Reply, String> {
        let deadline = Instant::now() + frist;
        let _ = self.writer.set_write_timeout(Some(frist));
        let payload = serde_json::to_string(r).map_err(|e| format!("Anfrage serialisieren: {e}"))?;
        let res = (|| -> Result<Reply, String> {
            writeln!(self.writer, "{payload}").map_err(|e| e.to_string())?;
            let mut buf = Vec::with_capacity(256);
            loop {
                let rest = deadline.saturating_duration_since(Instant::now());
                if rest.is_zero() {
                    return Err("Zeitüberschreitung beim Warten auf Plugin-Prozess".into());
                }
                let _ = self.writer.set_read_timeout(Some(rest));
                match self.reader.fill_buf() {
                    Ok([]) => {
                        if buf.is_empty() {
                            return Err("Plugin-Prozess antwortet nicht mehr".into());
                        }
                        break;
                    }
                    Ok(chunk) => {
                        if let Some(pos) = chunk.iter().position(|&b| b == b'\n') {
                            let take = pos + 1;
                            if buf.len() + take > Self::MAX_REPLY_BYTES {
                                return Err("Plugin-Antwort überschreitet Höchstgröße".into());
                            }
                            buf.extend_from_slice(&chunk[..take]);
                            self.reader.consume(take);
                            break;
                        }
                        let take = chunk.len();
                        if buf.len() + take > Self::MAX_REPLY_BYTES {
                            return Err("Plugin-Antwort überschreitet Höchstgröße".into());
                        }
                        buf.extend_from_slice(chunk);
                        self.reader.consume(take);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e.to_string()),
                }
            }
            let line = std::str::from_utf8(&buf).map_err(|e| format!("Ungültiges UTF-8 vom Worker: {e}"))?;
            serde_json::from_str(line).map_err(|e| e.to_string())
        })();
        let _ = self.writer.set_read_timeout(Some(Self::STANDARD_FRIST));
        let _ = self.writer.set_write_timeout(Some(Self::STANDARD_FRIST));
        res
    }

    pub fn request(&mut self, r: &Request) -> Result<Reply, String> {
        self.request_frist(r, Self::STANDARD_FRIST)
    }

    pub fn get_state(&mut self) -> Result<String, String> {
        let r = self.request(&Request::GetState)?;
        r.state_b64.ok_or(r.error.unwrap_or_default())
    }

    pub fn set_state(&mut self, s: &str) -> Result<(), String> {
        let r = self.request(&Request::SetState { state_b64: s.to_string() })?;
        if r.ok { Ok(()) } else { Err(r.error.unwrap_or_default()) }
    }

    pub fn info(&mut self) -> Result<serde_json::Value, String> {
        let r = self.request(&Request::Info)?;
        r.info.ok_or(r.error.unwrap_or_default())
    }

    /// Sanftes Beenden (L1): zuerst `Request::Quit` mit kurzer Frist, damit Plugins (und
    /// yabridge/Wine-Hilfsprozesse) sauber abbauen können; fällt sonst auf `SIGKILL` zurück.
    pub fn beenden_sanft(&mut self) {
        if self.is_alive() {
            let _ = self.request_frist(&Request::Quit, Duration::from_millis(200));
            let frist = Instant::now() + Duration::from_millis(200);
            while self.is_alive() && Instant::now() < frist {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.kill();
    }

    pub fn kill(&mut self) {
        let _ = pidfd_sigkill(&self.pidfd);
        let _ = self.child.wait();
    }
}

/// Sendet `SIGKILL` gezielt an den über `pidfd` referenzierten Prozess (verhindert
/// PID-Wiederverwendungs-TOCTOU gegenüber `libc::kill(pid, SIGKILL)`).
pub(crate) fn pidfd_sigkill(pidfd: &OwnedFd) -> std::io::Result<()> {
    let r = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            pidfd.as_raw_fd(),
            libc::SIGKILL,
            std::ptr::null::<libc::siginfo_t>(),
            0usize,
        )
    };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Ein `Worker`, der verworfen wird, nimmt seinen Prozess mit (kein verwaister Prozess,
/// kein Zombie). Ein schon beendeter Prozess wird nur eingesammelt.
impl Drop for Worker {
    fn drop(&mut self) {
        self.kill();
    }
}

/// /proc/<pid>/stat: verbrauchte CPU-Zeit (utime+stime) in Sekunden
pub fn cpu_seconds(pid: u32) -> Option<f64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &s[s.rfind(')')? + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ut: f64 = f.get(11)?.parse().ok()?;
    let st: f64 = f.get(12)?.parse().ok()?;
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    Some((ut + st) / hz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn worker_spawn_weist_ungueltiges_format_und_nul_ab() {
        let bad_fmt = PluginSpec {
            format: "scan".into(),
            path: "/tmp/x".into(),
            id: None,
            label: "ScanProbe".into(),
        };
        let err = Worker::spawn_mit_vorrat(&bad_fmt, 48000, osynth_ipc::NEBEN_VORRAT_STANDARD)
            .err()
            .expect("Format 'scan' muss abgewiesen werden");
        assert!(
            !err.contains("beim Laden beendet") && !err.starts_with("Start "),
            "Worker wurde mit ungültigem Format 'scan' gestartet: {err}"
        );

        let bad_path = PluginSpec {
            format: "clap".into(),
            path: "/usr/lib/clap/a\0b.clap".into(),
            id: None,
            label: "NulPath".into(),
        };
        let err = Worker::spawn_mit_vorrat(&bad_path, 48000, osynth_ipc::NEBEN_VORRAT_STANDARD)
            .err()
            .expect("NUL-Byte im Pfad muss abgewiesen werden");
        assert!(
            !err.starts_with("Start "),
            "NUL-Byte im Pfad erreichte Command::spawn: {err}"
        );

        let bad_id = PluginSpec {
            format: "clap".into(),
            path: "/usr/lib/clap/a.clap".into(),
            id: Some("bad\0id".into()),
            label: "NulId".into(),
        };
        let err = Worker::spawn_mit_vorrat(&bad_id, 48000, osynth_ipc::NEBEN_VORRAT_STANDARD)
            .err()
            .expect("NUL-Byte in ID muss abgewiesen werden");
        assert!(
            !err.starts_with("Start "),
            "NUL-Byte in ID erreichte Command::spawn: {err}"
        );

        let empty_path = PluginSpec {
            format: "vst3".into(),
            path: String::new(),
            id: None,
            label: "EmptyPath".into(),
        };
        let err = Worker::spawn_mit_vorrat(&empty_path, 48000, osynth_ipc::NEBEN_VORRAT_STANDARD)
            .err()
            .expect("leerer Pfad für vst3 muss abgewiesen werden");
        assert!(err.contains("leer"), "erwartete Leer-Meldung, erhielt: {err}");

        let bad_flag = PluginSpec {
            format: "--help".into(),
            path: "/usr/lib/clap/a.clap".into(),
            id: None,
            label: "Flag".into(),
        };
        let err = Worker::spawn_mit_vorrat(&bad_flag, 48000, osynth_ipc::NEBEN_VORRAT_STANDARD)
            .err()
            .expect("Flag als Format muss abgewiesen werden");
        assert!(err.contains("Format"), "erwartete Format-Meldung, erhielt: {err}");
    }

    #[test]
    fn pidfd_sigkill_beendet_zielprozess_und_trifft_nach_tod_niemanden() {
        let mut child = Command::new("/bin/sh").arg("-c").arg("sleep 30").spawn().unwrap();
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id() as libc::pid_t, 0) } as i32;
        assert!(raw >= 0, "pidfd_open fehlgeschlagen");
        let pidfd = unsafe { OwnedFd::from_raw_fd(raw) };

        pidfd_sigkill(&pidfd).expect("pidfd_sigkill muss laufendes Kind beenden");
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(libc::SIGKILL));

        // Nach dem Einsammeln zeigt pidfd auf keinen lebenden Prozess mehr (kein PID-Reuse-Treffer)
        let err = pidfd_sigkill(&pidfd).expect_err("nach wait() muss ESRCH kommen");
        assert_eq!(err.raw_os_error(), Some(libc::ESRCH));
    }
}
