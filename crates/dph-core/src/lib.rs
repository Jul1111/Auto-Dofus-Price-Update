//! Moteur de Dofus Price Helper, partagé par l'interface et la ligne de commande.
//!
//! Lecture de l'Hôtel de Vente (onglet Vente) : tableau « ACTUELLEMENT EN VENTE » (colonnes
//! Lot + Prix), menu « Quantité », prix moyen, champ « Prix du lot ». Calcul du prix, puis
//! saisie (collage Ctrl+V) et validation.

pub mod anchor;
pub mod autocal;
pub mod config;
pub mod digits;
pub mod engine;
pub mod error;
pub mod game;
pub mod history;
pub mod hotkeys;
pub mod img;
pub mod my_prices;
pub mod ocr;
pub mod paths;
pub mod platform;
pub mod pricing;
pub mod screen;
pub mod sync;
pub mod tesseract;
pub mod update;

pub use config::Config;
pub use error::{Error, Result};
