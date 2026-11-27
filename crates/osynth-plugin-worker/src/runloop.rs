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
        self.inner.borrow_mut().extra_fds.push(fd);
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
        for (k, p) in pfds.iter().enumerate().skip(1) {
            if p.revents != 0 {
                if k - 1 < fd_list.len() {
                    i.ready.push(p.fd);
                } else {
                    i.extra_ready = true;
                }
            }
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
