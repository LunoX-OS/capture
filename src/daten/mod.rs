pub mod abgleich;
pub mod eigene;
pub mod exe;
#[allow(dead_code)]
pub mod fassung;
pub mod gemeinsam;
pub mod griff;
pub mod neuigkeit;
pub mod sammlung;
pub mod steckbrief;

use std::path::{Path, PathBuf};

/// Wo alles liegt. Mit `--ordner` liegt es dort, und die echten Dateien bleiben unberuehrt.
#[derive(Clone, Debug)]
pub struct Orte {
    /// Einstellungen dieses Programms
    pub daten: PathBuf,
    pub gemeinsam: PathBuf,
    /// Lunox Deck, nur zum Lesen
    pub deck: PathBuf,
}
impl Orte {
    pub fn neu(ordner: Option<&Path>) -> Option<Self> {
        let daten = crate::einstellungen::datenordner(ordner)?;
        Some(Self { gemeinsam: gemeinsam::ordner(ordner).unwrap_or_else(|| daten.join("Lunox")), deck: daten.with_file_name("Lunox-PC"), daten })
    }
}
