//! Die drei Werks-Kits als Parametersätze.
//!
//! - **Rund:** im Charakter der analogen Drum-Machine von 1980: lange, weiche
//!   Kick, dünne Snare, Kuhglocke.
//! - **Druck:** im Charakter ihres Nachfolgers von 1983: kurze Kick mit Schub,
//!   kräftige Snare, helle Becken.
//! - **Hart:** modern: verzerrte Kick mit Klick, breite Snare, scharfe kurze Hats.

use super::KitArt;
use super::stimmen::{
    Clap, Fm, Kuhglocke, Metall, Rim, Shaker, Snare, Trommel, clap, fm, kuhglocke, metall, rim,
    shaker, snare, trommel,
};
use crate::typen::Rolle;

/// Frequenzen der sechs Rechtecke im Metall der klassischen Schaltung (Hz).
const METALL: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

fn gestimmt(faktor: f64) -> [f64; 6] {
    METALL.map(|f| f * faktor)
}

/// Rohsignal eines Klangs, noch ohne Abschluss (Blenden, Normieren).
pub(crate) fn roh(art: KitArt, rolle: Rolle) -> Vec<f64> {
    // Feste Saat je Kit und Rolle: Das Rauschen ist bei jedem Aufruf dasselbe.
    let saat = 0x05EE_D000 + (art as u64) * 100 + rolle as u64;
    match art {
        KitArt::Rund => rund(rolle, saat),
        KitArt::Druck => druck(rolle, saat),
        KitArt::Hart => hart(rolle, saat),
    }
}

fn rund(rolle: Rolle, saat: u64) -> Vec<f64> {
    match rolle {
        Rolle::Kick => trommel(
            &Trommel {
                f_ende: 48.0,
                schub: 110.0,
                t_schub: 0.006,
                fall: 14.0,
                t_fall: 0.06,
                halten: 0.0,
                t_aus: 0.22,
                saettigung: 0.8,
                klick: 0.05,
                rauschen: 0.0,
                laenge: 1.7,
            },
            saat,
        ),
        Rolle::Snare => snare(
            &Snare {
                f1: 180.0,
                f2: 331.0,
                fall: 0.25,
                t_fall: 0.01,
                t_koerper: 0.07,
                koerper: 0.9,
                rausch_hp: 1500.0,
                rausch_tp: 9000.0,
                t_rausch: 0.075,
                rauschen: 1.4,
                schnarr: 0.25,
                t_schnarr: 0.16,
                saettigung: 0.0,
                laenge: 0.9,
            },
            saat,
        ),
        Rolle::Clap => clap(
            &Clap {
                bp_f: 1050.0,
                bp_q: 1.5,
                hp_f: 600.0,
                zuendungen: 4,
                abstand: 0.0105,
                t_zuendung: 0.004,
                t_hall: 0.085,
                hall: 0.5,
                saettigung: 0.0,
                laenge: 0.9,
            },
            saat,
        ),
        Rolle::HatZu => metall(
            &Metall {
                frequenzen: METALL,
                metall: 1.0,
                rauschen: 0.15,
                bp_f: 8000.0,
                bp_q: 0.9,
                hp_f: 6500.0,
                anschlag: 0.0005,
                t_aus: 0.028,
                lang: 0.0,
                t_lang: 0.1,
                glocke: None,
                saettigung: 0.0,
                laenge: 0.35,
            },
            saat,
        ),
        Rolle::HatOffen => metall(
            &Metall {
                frequenzen: METALL,
                metall: 1.0,
                rauschen: 0.15,
                bp_f: 8000.0,
                bp_q: 0.9,
                hp_f: 6500.0,
                anschlag: 0.0005,
                t_aus: 0.2,
                lang: 0.3,
                t_lang: 0.3,
                glocke: None,
                saettigung: 0.0,
                laenge: 2.0,
            },
            saat,
        ),
        Rolle::Ride => metall(
            &Metall {
                frequenzen: gestimmt(1.12),
                metall: 1.0,
                rauschen: 0.1,
                bp_f: 5800.0,
                bp_q: 2.5,
                hp_f: 4500.0,
                anschlag: 0.0005,
                t_aus: 0.3,
                lang: 0.4,
                t_lang: 0.5,
                glocke: Some((3100.0, 0.2, 0.25)),
                saettigung: 0.0,
                laenge: 3.5,
            },
            saat,
        ),
        Rolle::Becken => metall(
            &Metall {
                frequenzen: METALL,
                metall: 1.0,
                rauschen: 0.35,
                bp_f: 6000.0,
                bp_q: 0.6,
                hp_f: 3500.0,
                anschlag: 0.001,
                t_aus: 0.35,
                lang: 0.5,
                t_lang: 0.65,
                glocke: None,
                saettigung: 0.0,
                laenge: 4.0,
            },
            saat,
        ),
        Rolle::Rim => rim(
            &Rim {
                toene: [(455.0, 1.0, 0.012), (1667.0, 0.8, 0.008), (0.0, 0.0, 1.0)],
                klick: 0.5,
                hp_f: 300.0,
                saettigung: 1.5,
                laenge: 0.2,
            },
            saat,
        ),
        Rolle::TomTief => trommel(&rund_tom(95.0, 0.2), saat),
        Rolle::TomHoch => trommel(&rund_tom(175.0, 0.15), saat),
        Rolle::Shaker => shaker(
            &Shaker {
                bp_f: 7500.0,
                bp_q: 1.0,
                hp_f: 5500.0,
                anschlag: 0.006,
                t_aus: 0.022,
                laenge: 0.3,
            },
            saat,
        ),
        Rolle::Perc => kuhglocke(&Kuhglocke {
            f1: 540.0,
            f2: 800.0,
            bp_f: 2640.0,
            bp_q: 1.0,
            t_kurz: 0.015,
            t_lang: 0.09,
            laenge: 0.9,
        }),
    }
}

fn rund_tom(f_ende: f64, t_aus: f64) -> Trommel {
    Trommel {
        f_ende,
        schub: f_ende * 0.6,
        t_schub: 0.008,
        fall: f_ende * 0.35,
        t_fall: 0.05,
        halten: 0.0,
        t_aus,
        saettigung: 0.5,
        klick: 0.03,
        rauschen: 0.04,
        laenge: 1.6,
    }
}

fn druck(rolle: Rolle, saat: u64) -> Vec<f64> {
    match rolle {
        Rolle::Kick => trommel(
            &Trommel {
                f_ende: 52.0,
                schub: 320.0,
                t_schub: 0.005,
                fall: 70.0,
                t_fall: 0.035,
                halten: 0.025,
                t_aus: 0.13,
                saettigung: 1.8,
                klick: 0.2,
                rauschen: 0.0,
                laenge: 1.1,
            },
            saat,
        ),
        Rolle::Snare => snare(
            &Snare {
                f1: 195.0,
                f2: 300.0,
                fall: 0.6,
                t_fall: 0.012,
                t_koerper: 0.055,
                koerper: 0.8,
                rausch_hp: 900.0,
                rausch_tp: 11000.0,
                t_rausch: 0.09,
                rauschen: 1.6,
                schnarr: 0.35,
                t_schnarr: 0.13,
                saettigung: 1.2,
                laenge: 1.0,
            },
            saat,
        ),
        Rolle::Clap => clap(
            &Clap {
                bp_f: 1300.0,
                bp_q: 1.6,
                hp_f: 800.0,
                zuendungen: 4,
                abstand: 0.009,
                t_zuendung: 0.0035,
                t_hall: 0.11,
                hall: 0.45,
                saettigung: 0.8,
                laenge: 1.1,
            },
            saat,
        ),
        Rolle::HatZu => metall(&druck_hat(0.035, 0.0, 0.4), saat),
        Rolle::HatOffen => metall(&druck_hat(0.2, 0.4, 1.8), saat),
        Rolle::Ride => metall(
            &Metall {
                frequenzen: gestimmt(1.5),
                metall: 1.0,
                rauschen: 0.3,
                bp_f: 7000.0,
                bp_q: 1.8,
                hp_f: 5000.0,
                anschlag: 0.0005,
                t_aus: 0.3,
                lang: 0.4,
                t_lang: 0.55,
                glocke: Some((3600.0, 0.25, 0.3)),
                saettigung: 0.0,
                laenge: 4.0,
            },
            saat,
        ),
        Rolle::Becken => metall(
            &Metall {
                frequenzen: gestimmt(1.37),
                metall: 1.0,
                rauschen: 0.6,
                bp_f: 7000.0,
                bp_q: 0.5,
                hp_f: 4000.0,
                anschlag: 0.001,
                t_aus: 0.4,
                lang: 0.5,
                t_lang: 0.7,
                glocke: None,
                saettigung: 0.0,
                laenge: 4.5,
            },
            saat,
        ),
        Rolle::Rim => rim(
            &Rim {
                toene: [(220.0, 0.5, 0.012), (500.0, 1.0, 0.01), (1000.0, 0.8, 0.007)],
                klick: 0.6,
                hp_f: 200.0,
                saettigung: 2.5,
                laenge: 0.2,
            },
            saat,
        ),
        Rolle::TomTief => trommel(&druck_tom(100.0, 0.15), saat),
        Rolle::TomHoch => trommel(&druck_tom(200.0, 0.11), saat),
        Rolle::Shaker => shaker(
            &Shaker {
                bp_f: 6500.0,
                bp_q: 0.8,
                hp_f: 4500.0,
                anschlag: 0.012,
                t_aus: 0.035,
                laenge: 0.4,
            },
            saat,
        ),
        // Conga
        Rolle::Perc => trommel(
            &Trommel {
                f_ende: 310.0,
                schub: 150.0,
                t_schub: 0.004,
                fall: 40.0,
                t_fall: 0.03,
                halten: 0.0,
                t_aus: 0.09,
                saettigung: 0.6,
                klick: 0.25,
                rauschen: 0.12,
                laenge: 0.8,
            },
            saat,
        ),
    }
}

fn druck_hat(t_aus: f64, lang: f64, laenge: f64) -> Metall {
    Metall {
        frequenzen: gestimmt(1.37),
        metall: 1.0,
        rauschen: 0.6,
        bp_f: 9500.0,
        bp_q: 0.7,
        hp_f: 7500.0,
        anschlag: 0.0005,
        t_aus,
        lang,
        t_lang: 0.25,
        glocke: None,
        saettigung: 0.0,
        laenge,
    }
}

fn druck_tom(f_ende: f64, t_aus: f64) -> Trommel {
    Trommel {
        f_ende,
        schub: f_ende,
        t_schub: 0.006,
        fall: f_ende * 0.5,
        t_fall: 0.06,
        halten: 0.01,
        t_aus,
        saettigung: 1.0,
        klick: 0.08,
        rauschen: 0.06,
        laenge: 1.7,
    }
}

fn hart(rolle: Rolle, saat: u64) -> Vec<f64> {
    match rolle {
        Rolle::Kick => trommel(
            &Trommel {
                f_ende: 50.0,
                schub: 520.0,
                t_schub: 0.007,
                fall: 90.0,
                t_fall: 0.045,
                halten: 0.07,
                t_aus: 0.12,
                saettigung: 4.5,
                klick: 0.35,
                rauschen: 0.0,
                laenge: 1.1,
            },
            saat,
        ),
        Rolle::Snare => snare(
            &Snare {
                f1: 205.0,
                f2: 370.0,
                fall: 1.0,
                t_fall: 0.008,
                t_koerper: 0.06,
                koerper: 1.0,
                rausch_hp: 1200.0,
                rausch_tp: 12000.0,
                t_rausch: 0.09,
                rauschen: 2.0,
                schnarr: 0.3,
                t_schnarr: 0.12,
                saettigung: 1.6,
                laenge: 1.2,
            },
            saat,
        ),
        Rolle::Clap => clap(
            &Clap {
                bp_f: 1700.0,
                bp_q: 1.1,
                hp_f: 900.0,
                zuendungen: 3,
                abstand: 0.007,
                t_zuendung: 0.003,
                t_hall: 0.11,
                hall: 0.5,
                saettigung: 2.0,
                laenge: 1.3,
            },
            saat,
        ),
        Rolle::HatZu => metall(&hart_hat(0.018, 0.0, 0.25), saat),
        Rolle::HatOffen => metall(&hart_hat(0.18, 0.35, 1.6), saat),
        Rolle::Ride => metall(
            &Metall {
                frequenzen: gestimmt(1.9),
                metall: 0.8,
                rauschen: 0.5,
                bp_f: 8000.0,
                bp_q: 1.5,
                hp_f: 6000.0,
                anschlag: 0.0005,
                t_aus: 0.25,
                lang: 0.45,
                t_lang: 0.5,
                glocke: Some((4300.0, 0.2, 0.2)),
                saettigung: 0.0,
                laenge: 3.5,
            },
            saat,
        ),
        Rolle::Becken => metall(
            &Metall {
                frequenzen: gestimmt(1.9),
                metall: 0.5,
                rauschen: 0.8,
                bp_f: 8000.0,
                bp_q: 0.5,
                hp_f: 4500.0,
                anschlag: 0.001,
                t_aus: 0.4,
                lang: 0.45,
                t_lang: 0.7,
                glocke: None,
                saettigung: 0.0,
                laenge: 4.5,
            },
            saat,
        ),
        Rolle::Rim => rim(
            &Rim {
                toene: [(430.0, 0.6, 0.01), (1850.0, 1.0, 0.006), (3100.0, 0.4, 0.004)],
                klick: 1.0,
                hp_f: 350.0,
                saettigung: 3.0,
                laenge: 0.15,
            },
            saat,
        ),
        Rolle::TomTief => trommel(&hart_tom(85.0, 0.14), saat),
        Rolle::TomHoch => trommel(&hart_tom(165.0, 0.11), saat),
        Rolle::Shaker => shaker(
            &Shaker {
                bp_f: 9000.0,
                bp_q: 0.9,
                hp_f: 7000.0,
                anschlag: 0.008,
                t_aus: 0.025,
                laenge: 0.3,
            },
            saat,
        ),
        Rolle::Perc => fm(&Fm {
            traeger: 620.0,
            verhaeltnis: 1.41,
            index: 3.5,
            t_index: 0.03,
            t_aus: 0.09,
            laenge: 0.9,
        }),
    }
}

fn hart_hat(t_aus: f64, lang: f64, laenge: f64) -> Metall {
    Metall {
        frequenzen: gestimmt(1.9),
        metall: 0.35,
        rauschen: 1.0,
        bp_f: 10500.0,
        bp_q: 0.7,
        hp_f: 8500.0,
        anschlag: 0.0004,
        t_aus,
        lang,
        t_lang: 0.22,
        glocke: None,
        saettigung: 0.0,
        laenge,
    }
}

fn hart_tom(f_ende: f64, t_aus: f64) -> Trommel {
    Trommel {
        f_ende,
        schub: f_ende * 2.2,
        t_schub: 0.006,
        fall: f_ende * 0.7,
        t_fall: 0.05,
        halten: 0.02,
        t_aus,
        saettigung: 2.5,
        klick: 0.15,
        rauschen: 0.08,
        laenge: 1.7,
    }
}
