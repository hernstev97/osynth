//! Denormal-Schutz: FTZ und DAZ im Audio-Thread.
//!
//! Rekursive Filter und Hüllkurven laufen bei Stille gegen 0 und geraten dabei in den Bereich
//! der denormalen Zahlen, die auf x86 um ein Vielfaches langsamer rechnen. Mit FTZ (Flush To
//! Zero) und DAZ (Denormals Are Zero) im MXCSR-Register werden sie zu 0.
//!
//! Der Schutz gilt je Thread. [`Schutz::an`] am Anfang jedes Audio-Blocks setzen; beim Verlassen
//! stellt er den alten Zustand wieder her (wichtig, wenn der Block im Thread des Aufrufers läuft,
//! z. B. beim Export oder in Tests).

/// Setzt FTZ und DAZ, solange der Wert lebt.
pub struct Schutz {
    #[cfg(target_arch = "x86_64")]
    alt: u32,
    #[cfg(target_arch = "aarch64")]
    alt: u64,
}

#[cfg(target_arch = "x86_64")]
const FTZ_DAZ: u32 = 0x8000 | 0x0040;
/// FPCR: FZ (Bit 24)
#[cfg(target_arch = "aarch64")]
const FZ: u64 = 1 << 24;

impl Schutz {
    #[inline]
    pub fn an() -> Schutz {
        #[cfg(target_arch = "x86_64")]
        {
            let mut alt: u32 = 0;
            // SAFETY: STMXCSR/LDMXCSR lesen und schreiben nur das Steuerregister dieses Threads.
            unsafe {
                core::arch::asm!("stmxcsr [{}]", in(reg) &mut alt, options(nostack, preserves_flags));
                let neu = alt | FTZ_DAZ;
                core::arch::asm!("ldmxcsr [{}]", in(reg) &neu, options(nostack, preserves_flags, readonly));
            }
            Schutz { alt }
        }
        #[cfg(target_arch = "aarch64")]
        {
            let alt: u64;
            // SAFETY: FPCR ist das Steuerregister dieses Threads.
            unsafe {
                core::arch::asm!("mrs {}, fpcr", out(reg) alt, options(nomem, nostack, preserves_flags));
                core::arch::asm!("msr fpcr, {}", in(reg) alt | FZ, options(nomem, nostack, preserves_flags));
            }
            Schutz { alt }
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Schutz {}
        }
    }

    /// Sind FTZ und DAZ in diesem Thread gerade gesetzt?
    pub fn aktiv() -> bool {
        #[cfg(target_arch = "x86_64")]
        {
            let mut jetzt: u32 = 0;
            // SAFETY: wie oben
            unsafe { core::arch::asm!("stmxcsr [{}]", in(reg) &mut jetzt, options(nostack, preserves_flags)) };
            jetzt & FTZ_DAZ == FTZ_DAZ
        }
        #[cfg(target_arch = "aarch64")]
        {
            let jetzt: u64;
            // SAFETY: wie oben
            unsafe { core::arch::asm!("mrs {}, fpcr", out(reg) jetzt, options(nomem, nostack, preserves_flags)) };
            jetzt & FZ == FZ
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            false
        }
    }
}

impl Drop for Schutz {
    #[inline]
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: wie oben
        unsafe {
            core::arch::asm!("ldmxcsr [{}]", in(reg) &self.alt, options(nostack, preserves_flags, readonly));
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: wie oben
        unsafe {
            core::arch::asm!("msr fpcr, {}", in(reg) self.alt, options(nomem, nostack, preserves_flags));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn denormale_werden_null_und_der_alte_zustand_kommt_zurueck() {
        let klein = std::hint::black_box(1.0e-39f32);
        assert!(klein.is_subnormal());
        assert!(!Schutz::aktiv());
        {
            let _s = Schutz::an();
            assert!(Schutz::aktiv());
            // DAZ: ein denormaler Eingang zählt als 0; FTZ: ein denormales Ergebnis wird 0
            assert_eq!(std::hint::black_box(klein) * std::hint::black_box(2.0f32), 0.0);
            assert_eq!(std::hint::black_box(1.0e-30f32) * std::hint::black_box(1.0e-10f32), 0.0);
        }
        assert!(!Schutz::aktiv());
        assert!(std::hint::black_box(klein) * std::hint::black_box(2.0f32) > 0.0);
    }
}
