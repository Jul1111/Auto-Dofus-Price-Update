//! Capture de l'écran.
//!
//! Le moteur ne lit l'écran qu'à travers [`Screen`] : les tests lui donnent une capture
//! enregistrée ([`ImageScreen`]), l'outil la vraie capture Windows.

use crate::error::Result;
use crate::img::{Bgr, Region};

pub trait Screen: Send + Sync {
    /// Image de la zone (coordonnées de l'écran virtuel, qui peut commencer en négatif).
    fn grab(&self, region: Region) -> Result<Bgr>;
    /// Rectangle de TOUS les écrans.
    fn bounds(&self) -> Region;
}

/// Écran simulé : une capture enregistrée, découpée comme la version Python
/// (`src[y:y+h, x:x+w]`).
pub struct ImageScreen {
    pub img: Bgr,
}

impl ImageScreen {
    pub fn new(img: Bgr) -> Self {
        Self { img }
    }

    pub fn load(path: &std::path::Path) -> Result<Self> {
        Ok(Self { img: Bgr::load(path)? })
    }
}

impl Screen for ImageScreen {
    fn grab(&self, r: Region) -> Result<Bgr> {
        Ok(self.img.crop(r.0 as i64, r.1 as i64, r.2 as i64, r.3 as i64))
    }

    fn bounds(&self) -> Region {
        (0, 0, self.img.w as i32, self.img.h as i32)
    }
}
