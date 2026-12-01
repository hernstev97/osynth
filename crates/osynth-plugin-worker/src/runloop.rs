//! Ereignisschleife des Hauptthreads im Plugin-Prozess.
//! Plugins (VST3 über IRunLoop, CLAP über posix-fd/timer) melden hier Dateideskriptoren
//! (meist ihre eigene X11-Verbindung) und Timer an. Wir rufen sie zurück, wenn etwas anliegt.
use std::cell::RefCell;
use std::os::fd::RawFd;
use std::rc::Rc;
use vst3::ComPtr;
use vst3::Steinberg::Linux::{IEventHandler, IEventHandlerTrait, ITimerHandler, ITimerHandlerTrait};

#[derive(Clone)]
pub enum Target {
    Vst3Fd(ComPtr<IEventHandler>),
    Vst3Timer(ComPtr<ITimerHandler>),
    ClapFd,
    ClapTimer(u32),
}

/// Was für CLAP angefallen ist (das CLAP-Plugin wird von seiner MainSide aufgerufen).
#[derive(Clone, Copy, Debug)]
pub enum ClapFired {
    Fd(RawFd),
    Timer(u32),
}

struct Timer {
    id: u32,
    period_ms: u64,
    due: u64,
    target: Target,
}

#[derive(Default)]
struct Inner {
    fds: Vec<(RawFd, Target)>,
    timers: Vec<Timer>,
    next_timer_id: u32,
    ready: Vec<RawFd>,
    clap_fired: Vec<ClapFired>,
    extra_fds: Vec<RawFd>,
    extra_ready: bool,
}

pub struct RunLoop {
    inner: RefCell<Inner>,
}
pub type RunLoopRef = Rc<RunLoop>;

fn now_ms() -> u64 {
    osynth_ipc::now_ns() / 1_000_000
}

impl RunLoop {
    pub fn new() -> RunLoopRef {
        Rc::new(Self { inner: RefCell::new(Inner { next_timer_id: 1, ..Default::default() }) })
    }

    pub fn add_fd(&self, fd: RawFd, t: Target) {
        self.inner.borrow_mut().fds.push((fd, t));
    }
    pub fn remove_fd_vst3(&self, h: *mut IEventHandler) {
        self.inner.borrow_mut().fds.retain(|(_, t)| !matches!(t, Target::Vst3Fd(p) if p.as_ptr() == h));
    }
    pub fn remove_fd(&self, fd: RawFd) {
        self.inner.borrow_mut().fds.retain(|(f, _)| *f != fd);
    }
    pub fn add_timer(&self, period_ms: u64, t: Target) -> u32 {
        let mut i = self.inner.borrow_mut();
        let id = match t {
            Target::ClapTimer(id) => id,
            _ => {
                let id = i.next_timer_id;
                i.next_timer_id += 1;
                id
            }
        };
        i.timers.push(Timer { id, period_ms: period_ms.max(1), due: now_ms() + period_ms.max(1), target: t });
        id
    }
    pub fn next_clap_timer_id(&self) -> u32 {
        let mut i = self.inner.borrow_mut();
        let id = i.next_timer_id;
        i.next_timer_id += 1;
        id
    }
    pub fn remove_timer_vst3(&self, h: *mut ITimerHandler) {
        self.inner.borrow_mut().timers.retain(|t| !matches!(&t.target, Target::Vst3Timer(p) if p.as_ptr() == h));
    }
    pub fn remove_timer(&self, id: u32) {
        self.inner.borrow_mut().timers.retain(|t| t.id != id);
    }
    /// zusätzliche eigene Deskriptoren (unsere X11-Verbindung)
    pub fn add_extra_fd(&self, fd: RawFd) {
        let mut i = self.inner.borrow_mut();
        if !i.extra_fds.contains(&fd) {
            i.extra_fds.push(fd);
        }
    }
    /// Deskriptor vor dem Schließen wieder austragen (verhindert POLLNVAL-Busy-Spin, K1).
    pub fn remove_extra_fd(&self, fd: RawFd) {
        self.inner.borrow_mut().extra_fds.retain(|f| *f != fd);
    }
    pub fn take_extra_ready(&self) -> bool {
        std::mem::take(&mut self.inner.borrow_mut().extra_ready)
    }
    pub fn take_clap_fired(&self) -> Vec<ClapFired> {
        std::mem::take(&mut self.inner.borrow_mut().clap_fired)
    }
    pub fn counts(&self) -> (usize, usize) {
        let i = self.inner.borrow();
        (i.fds.len(), i.timers.len())
    }

    /// Wartet auf Steuer-Socket, Plugin-Deskriptoren oder den nächsten Timer.
    /// Gibt zurück, ob der Steuer-Socket lesbar ist.
    pub fn poll_once(&self, ctrl_fd: RawFd, max_ms: i32) -> bool {
        let mut pfds = vec![libc::pollfd { fd: ctrl_fd, events: libc::POLLIN, revents: 0 }];
        let (fd_list, extra, timeout) = {
            let i = self.inner.borrow();
            let now = now_ms();
            let next = i.timers.iter().map(|t| t.due.saturating_sub(now)).min().unwrap_or(max_ms as u64);
            (i.fds.iter().map(|(f, _)| *f).collect::<Vec<_>>(), i.extra_fds.clone(), next.min(max_ms as u64) as i32)
        };
        for f in fd_list.iter().chain(extra.iter()) {
            pfds.push(libc::pollfd { fd: *f, events: libc::POLLIN, revents: 0 });
        }
        unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as _, timeout) };
        let mut i = self.inner.borrow_mut();
        i.ready.clear();
        let mut ungueltig_fds = Vec::new();
        let mut ungueltig_extra = Vec::new();
        for (k, p) in pfds.iter().enumerate().skip(1) {
            if p.revents == 0 {
                continue;
            }
            if (p.revents & libc::POLLNVAL) != 0 {
                // Geschlossener FD darf niemals eine 100-%-CPU-POLLNVAL-Schleife auslösen (K1).
                if k - 1 < fd_list.len() {
                    ungueltig_fds.push(p.fd);
                } else {
                    ungueltig_extra.push(p.fd);
                }
                continue;
            }
            if k - 1 < fd_list.len() {
                i.ready.push(p.fd);
            } else {
                i.extra_ready = true;
            }
        }
        if !ungueltig_fds.is_empty() {
            i.fds.retain(|(f, _)| !ungueltig_fds.contains(f));
        }
        if !ungueltig_extra.is_empty() {
            i.extra_fds.retain(|f| !ungueltig_extra.contains(f));
        }
        pfds[0].revents != 0
    }

    /// Ruft fällige Plugin-Rückrufe auf (außerhalb jeder Ausleihe, Plugins dürfen sich dabei neu anmelden).
    pub fn dispatch(&self) {
        let mut calls: Vec<(Target, RawFd)> = Vec::new();
        {
            let mut i = self.inner.borrow_mut();
            let ready = std::mem::take(&mut i.ready);
            for fd in ready {
                for (f, t) in &i.fds {
                    if *f == fd {
                        calls.push((t.clone(), fd));
                    }
                }
            }
            let now = now_ms();
            for t in i.timers.iter_mut() {
                if t.due <= now {
                    calls.push((t.target.clone(), -1));
                    t.due = now + t.period_ms;
                }
            }
        }
        for (t, fd) in calls {
            match t {
                Target::Vst3Fd(h) => unsafe {
                    h.onFDIsSet(fd);
                },
                Target::Vst3Timer(h) => unsafe {
                    h.onTimer();
                },
                Target::ClapFd => self.inner.borrow_mut().clap_fired.push(ClapFired::Fd(fd)),
                Target::ClapTimer(id) => self.inner.borrow_mut().clap_fired.push(ClapFired::Timer(id)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn remove_extra_fd_und_pollnval_verhindern_busy_spin() {
        let mut ctrl = [-1i32; 2];
        let mut extra = [-1i32; 2];
        assert_eq!(unsafe { libc::pipe(ctrl.as_mut_ptr()) }, 0);
        assert_eq!(unsafe { libc::pipe(extra.as_mut_ptr()) }, 0);
        let rl = RunLoop::new();
        rl.add_extra_fd(extra[0]);
        // 1) Ordnungsgemäßes Entfernen vor close()
        rl.remove_extra_fd(extra[0]);
        unsafe {
            libc::close(extra[0]);
            libc::close(extra[1]);
        }
        let t0 = Instant::now();
        assert!(!rl.poll_once(ctrl[0], 30));
        assert!(t0.elapsed() >= Duration::from_millis(20), "poll_once muss warten statt zu spinnen");

        // 2) Defensiv: Selbst falls ein FD ohne remove_extra_fd geschlossen wurde, räumt
        //    poll_once ihn beim ersten POLLNVAL sofort aus, sodass der zweite Aufruf wartet.
        let mut extra2 = [-1i32; 2];
        assert_eq!(unsafe { libc::pipe(extra2.as_mut_ptr()) }, 0);
        let high = unsafe { libc::fcntl(extra2[0], libc::F_DUPFD, 850) };
        assert!(high >= 850);
        rl.add_extra_fd(high);
        unsafe {
            libc::close(extra2[0]);
            libc::close(extra2[1]);
            libc::close(high);
        }
        let _ = rl.poll_once(ctrl[0], 30);
        let t1 = Instant::now();
        assert!(!rl.poll_once(ctrl[0], 30));
        assert!(t1.elapsed() >= Duration::from_millis(20), "nach POLLNVAL-Bereinigung darf kein Spin bleiben");

        unsafe {
            libc::close(ctrl[0]);
            libc::close(ctrl[1]);
        }
    }
}
