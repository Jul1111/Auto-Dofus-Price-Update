//! Appel de Tesseract (exécutable externe), comme pytesseract.
//!
//! Tesseract sert de lecteur de secours et à apprendre les chiffres (voir `digits`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::img::Gray;

/// Un mot (ou une ligne de structure, texte vide) de la sortie TSV de Tesseract,
/// comme une entrée de `pytesseract.image_to_data(output_type=DICT)`.
#[derive(Clone, Debug, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub conf: f64,
    pub block_num: i32,
    pub par_num: i32,
    pub line_num: i32,
    pub word_num: i32,
}

pub type OcrData = Vec<OcrWord>;

fn blacklist(keep: &str) -> String {
    let letters = ('a'..='z').chain('A'..='Z');
    let punct = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars();
    letters.chain(punct).filter(|c| !"\"'\\".contains(*c) && !keep.contains(*c)).collect()
}

/// Chiffres seulement, par une liste NOIRE (lettres + ponctuation) : une liste blanche sans
/// espace colle « 1 789 » en un mot et la confiance tombe à ~0.
pub fn ocr_args() -> Vec<String> {
    vec!["--psm".into(), "6".into(), "-c".into(), format!("tessedit_char_blacklist={}", blacklist(""))]
}

/// Compteur « 21/100 lots en vente » : même liste noire SANS « / », une seule ligne.
pub fn count_args() -> Vec<String> {
    vec!["--psm".into(), "7".into(), "-c".into(), format!("tessedit_char_blacklist={}", blacklist("/"))]
}

pub const MIN_TESSERACT: (u32, u32) = (5, 0);

/// (chemin, version, origine « installé » / « inclus ») d'un Tesseract trouvé.
type Candidate = (PathBuf, Option<(u32, u32)>, &'static str);

/// Délai maximal d'une lecture (quelques dixièmes de seconde d'habitude) : au-delà, Tesseract
/// est arrêté, sinon une lecture bloquée bloquerait l'outil (« occupé » pour toujours).
pub const TESSERACT_TIMEOUT: Duration = Duration::from_secs(10);

/// Lance `cmd`, lui envoie `input` sur l'entrée standard et attend sa fin au plus `timeout`.
/// Passé ce délai, le processus est tué et une erreur est renvoyée.
pub fn run_with_timeout(mut cmd: Command, input: &[u8], timeout: Duration) -> std::io::Result<Output> {
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // Écriture et lectures dans des fils : un processus qui ne lit pas (ou n'écrit plus) ne
    // peut pas bloquer ce fil-ci.
    let (tx, rx) = mpsc::channel::<(usize, Vec<u8>)>();
    if let Some(mut stdin) = child.stdin.take() {
        let data = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
    }
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
        child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
    ];
    for (i, pipe) in pipes.into_iter().enumerate() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            let _ = tx.send((i, buf));
        });
    }
    let deadline = Instant::now() + timeout;
    let mut outs: [Option<Vec<u8>>; 2] = [None, None];
    while outs.iter().any(Option::is_none) {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((i, buf)) => outs[i] = Some(buf),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("pas de réponse en {} s, lecture abandonnée", timeout.as_secs_f64()),
                ));
            }
        }
    }
    let [stdout, stderr] = outs.map(Option::unwrap_or_default);
    Ok(Output { status: child.wait()?, stdout, stderr })
}

#[derive(Clone, Debug)]
pub struct Tesseract {
    pub cmd: PathBuf,
    /// « Tesseract 5.5 (installé) » : affiché au démarrage.
    pub used: String,
}

fn command(cmd: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de fenêtre console
    }
    c
}

/// (majeure, mineure) de `cmd --version`, `None` si illisible ou pas un Tesseract.
pub fn tesseract_version(cmd: &Path) -> Option<(u32, u32)> {
    let out = command(cmd).arg("--version").output().ok()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let re = regex::Regex::new(r"(?i)tesseract\s+v?(\d+)\.(\d+)").unwrap();
    let c = re.captures(&text)?;
    Some((c[1].parse().ok()?, c[2].parse().ok()?))
}

/// Dossiers où brew / apt installent Tesseract : une application lancée depuis le Finder ou
/// un menu ne reçoit pas le PATH du terminal (`/opt/homebrew/bin` en est absent).
const UNIX_BIN_DIRS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/opt/local/bin"];

fn which(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let extra = if cfg!(windows) { &[][..] } else { &UNIX_BIN_DIRS[..] };
    path.into_iter().chain(extra.iter().map(PathBuf::from)).map(|d| d.join(&exe)).find(|p| p.is_file())
}

/// Comment installer Tesseract sur ce système.
fn install_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "Installer Tesseract (brew install tesseract)"
    } else if cfg!(target_os = "linux") {
        "Installer Tesseract (sudo apt install tesseract-ocr, ou le paquet tesseract de votre distribution)"
    } else {
        "Installer Tesseract (version 5 ou plus)"
    }
}

impl Tesseract {
    /// Choisit le Tesseract à utiliser : celui des réglages ou du PATH en version >= 5,
    /// sinon celui livré avec l'outil, sinon un Tesseract plus ancien (mieux que rien).
    /// Retourne aussi un avertissement éventuel.
    pub fn setup(config_cmd: &str, bundled: Option<&Path>) -> std::result::Result<(Tesseract, Option<String>), String> {
        let mut installed: Vec<PathBuf> = Vec::new();
        for c in [(!config_cmd.is_empty()).then(|| PathBuf::from(config_cmd)), which("tesseract")].into_iter().flatten() {
            if c.exists() && !installed.contains(&c) {
                installed.push(c);
            }
        }
        let candidates: Vec<Candidate> = installed
            .into_iter()
            .map(|c| {
                let v = tesseract_version(&c);
                (c, v, "installé")
            })
            .collect();
        let mut good: Vec<_> = candidates.iter().filter(|c| c.1.is_some_and(|v| v >= MIN_TESSERACT)).cloned().collect();
        if good.is_empty() {
            if let Some(b) = bundled.filter(|b| b.exists()) {
                good.push((b.to_path_buf(), tesseract_version(b), "inclus"));
            }
        }
        let pick = good.into_iter().next().or_else(|| candidates.into_iter().find(|c| c.1.is_some()));
        let Some((cmd, ver, origin)) = pick else {
            return Err(format!(
                "Tesseract introuvable. {} ou corriger TESSERACT_CMD dans dofus_price_helper_config.json.",
                install_hint()
            ));
        };
        let used = match ver {
            Some((a, b)) => format!("Tesseract {a}.{b} ({origin})"),
            None => format!("Tesseract ({origin})"),
        };
        let warn = ver
            .filter(|v| *v < MIN_TESSERACT)
            .map(|(a, b)| format!("Tesseract {a}.{b} est ancien : la version 5 ou plus est recommandée (lectures plus fiables)."));
        Ok((Tesseract { cmd, used }, warn))
    }

    fn run(&self, img: &Gray, args: &[String], ext: &str) -> Result<String> {
        let mut cmd = command(&self.cmd);
        // Un seul fil par Tesseract : sur ces petites images, le multi-fil d'OpenMP ralentit
        // (et plusieurs lectures en parallèle se gênaient : ×100 plus lent).
        cmd.env("OMP_THREAD_LIMIT", "1").args(["stdin", "stdout"]).args(args).arg(ext);
        let out = run_with_timeout(cmd, &img.to_png(), TESSERACT_TIMEOUT)
            .map_err(|e| Error::Tesseract(format!("{} : {e}", self.cmd.display())))?;
        if !out.status.success() {
            return Err(Error::Tesseract(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Équivalent de `pytesseract.image_to_data(img, config=..., output_type=DICT)`.
    pub fn image_to_data(&self, img: &Gray, args: &[String]) -> Result<OcrData> {
        Ok(parse_tsv(&self.run(img, args, "tsv")?))
    }

    /// Équivalent de `pytesseract.image_to_string(img, config=...)`.
    pub fn image_to_string(&self, img: &Gray, args: &[String]) -> Result<String> {
        self.run(img, args, "txt")
    }
}

/// Sortie TSV de Tesseract -> mots.
pub fn parse_tsv(tsv: &str) -> OcrData {
    let mut out = Vec::new();
    for line in tsv.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 11 {
            continue;
        }
        let n = |i: usize| cols[i].trim().parse::<i32>().unwrap_or(0);
        out.push(OcrWord {
            block_num: n(2),
            par_num: n(3),
            line_num: n(4),
            word_num: n(5),
            left: n(6),
            top: n(7),
            width: n(8),
            height: n(9),
            conf: cols[10].trim().parse::<f64>().unwrap_or(-1.0),
            text: cols.get(11).copied().unwrap_or("").to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hung_process_is_killed_after_timeout() {
        #[cfg(windows)]
        let cmd = {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"]);
            c
        };
        #[cfg(not(windows))]
        let cmd = {
            let mut c = Command::new("sleep");
            c.arg("30");
            c
        };
        let t0 = Instant::now();
        let err = run_with_timeout(cmd, b"", Duration::from_millis(500)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(t0.elapsed() < Duration::from_secs(10), "rendu la main sans attendre la fin");
    }

    #[test]
    fn blacklist_has_no_quotes_and_keeps_slash_for_counter() {
        let a = ocr_args()[3].clone();
        assert!(!a.contains('"') && !a.contains('\'') && !a.contains('\\') && a.contains('/'));
        assert!(!count_args()[3].contains('/'));
        assert!(!a.chars().any(|c| c.is_ascii_digit()));
    }

    #[test]
    fn tsv_parsing() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   1\t1\t0\t0\t0\t0\t0\t0\t100\t50\t-1\t\n\
                   5\t1\t1\t1\t1\t1\t10\t12\t30\t14\t96.5\t1789\n";
        let d = parse_tsv(tsv);
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].text, "1789");
        assert_eq!((d[1].left, d[1].top, d[1].width, d[1].height, d[1].conf), (10, 12, 30, 14, 96.5));
        assert_eq!(d[0].conf, -1.0);
    }
}
