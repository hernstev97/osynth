//! Wiederverwendbare DSP-Bausteine der eigenen Geräte. Jeder Baustein steht für sich, ist
//! einzeln getestet und im Audio-Thread frei von Speicherreservierung, Sperren und I/O.
//!
//! Geplant (OSY-59 bis OSY-62 bauen darauf auf): Filter ohne Kurvenverzerrung nahe Nyquist,
//! Pegel-Detektoren und Hüllkurven, Oversampling, Parameter-Glättung, Analyzer, später lineare
//! Phase.
pub mod abgriff;
pub mod analog;
pub mod denormal;
pub mod fenster;
pub mod huellkurve;
pub mod phasenteiler;
pub mod saettigung;
pub mod spektrum;
pub mod ueberabtastung;
pub mod filter;
pub mod glaettung;
