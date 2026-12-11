//! Erreurs du moteur.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("image : {0}")]
    Image(#[from] image::ImageError),
    #[error("Tesseract : {0}")]
    Tesseract(String),
    #[error("capture d'écran : {0}")]
    Screen(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
