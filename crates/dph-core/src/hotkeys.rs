//! Raccourcis globaux lus dans l'état RÉEL du clavier.
//!
//! Comme la version Python : l'état des touches est demandé à Windows ~60 fois par seconde
//! (rien ne peut « mourir » en silence, une touche dont un relâchement a été manqué ne bloque
//! rien), complété par un hook bas niveau minimal pour Ctrl/Alt/Maj/Windows (après un Ctrl+F3,
//! Windows peut ne plus voir Ctrl dans l'état du clavier alors qu'il est tenu). Les touches ne
//! sont jamais bloquées : F1 continue d'arriver aux autres programmes.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::sync::LockExt;

pub const HOTKEY_POLL: Duration = Duration::from_millis(15);

pub type Mods = BTreeSet<&'static str>;

fn mod_name(p: &str) -> Option<&'static str> {
    Some(match p {
        "ctrl" | "control" | "left ctrl" | "right ctrl" => "ctrl",
        "alt" | "left alt" | "right alt" | "alt gr" => "alt",
        "shift" | "left shift" | "right shift" => "shift",
        "windows" | "win" | "left windows" | "right windows" => "win",
        _ => return None,
    })
}

/// Codes de touche virtuelle des modificateurs (générique ET gauche/droite).
pub const MOD_VKS: [(&str, &[u16]); 4] =
    [("ctrl", &[0x11, 0xA2, 0xA3]), ("alt", &[0x12, 0xA4, 0xA5]), ("shift", &[0x10, 0xA0, 0xA1]), ("win", &[0x5B, 0x5C])];

/// Nom de touche (comme dans les réglages) -> code de touche virtuelle Windows.
pub fn key_vk(name: &str) -> Option<u16> {
    let name = name.trim().to_lowercase();
    let named = match name.as_str() {
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" => 0x0D,
        "pause" => 0x13,
        "caps lock" => 0x14,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "page up" => 0x21,
        "page down" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "print screen" => 0x2C,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "num lock" => 0x90,
        "scroll lock" => 0x91,
        "*" | "multiply" => 0x6A, // pavé numérique (Alt+* de la version Python)
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        #[cfg(windows)]
        {
            // selon la disposition du clavier (AZERTY…)
            let r = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::VkKeyScanW(c as u16) };
            if r != -1 && (r & 0xFF) != 0xFF {
                return Some((r & 0xFF) as u16);
            }
        }
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u16);
        }
    }
    None
}

/// « ctrl+alt+f12 » -> ({ctrl, alt}, VK de F12).
pub fn parse_combo(combo: &str) -> Result<(Mods, u16), String> {
    let parts: Vec<String> = combo.split('+').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect();
    // « alt+* » : le « + » final appartient à la touche « * »… et « ctrl++ » n'existe pas.
    let Some((main, mods_s)) = parts.split_last() else { return Err("raccourci vide".into()) };
    let mut mods = Mods::new();
    for p in mods_s {
        mods.insert(mod_name(p).ok_or_else(|| format!("« {p} » n'est pas Ctrl, Alt, Maj ou Windows"))?);
    }
    if mod_name(main).is_some() {
        return Err("il manque la touche principale (Ctrl, Alt, Maj seuls ne suffisent pas)".into());
    }
    let vk = key_vk(main).ok_or_else(|| format!("touche inconnue « {main} »"))?;
    Ok((mods, vk))
}

/// Source de l'état du clavier (Windows : GetAsyncKeyState ; tests : simulée).
pub trait KeyState: Send + Sync {
    fn is_down(&self, vk: u16) -> bool;
    /// Modificateurs vus par le hook bas niveau (vide si pas de hook).
    fn hook_mods(&self) -> Mods {
        Mods::new()
    }
}

type Callback = Arc<dyn Fn() + Send + Sync>;

struct Binding {
    combo: String,
    mods: Mods,
    vk: u16,
    cb: Callback,
}

/// Raccourcis globaux : action au moment où la touche principale s'enfonce, avec EXACTEMENT
/// les modificateurs demandés (Ctrl+F3 ne déclenche pas F3, ni l'inverse). Les actions sont
/// appelées dans le fil de lecture : elles doivent être courtes (mettre une tâche en file).
pub struct HotkeyPoller {
    state: Arc<dyn KeyState>,
    inner: Mutex<(Vec<Binding>, HashMap<String, bool>)>,
    pub errors: Mutex<Vec<String>>,
}

impl HotkeyPoller {
    pub fn new(state: Arc<dyn KeyState>) -> Arc<Self> {
        Arc::new(Self { state, inner: Mutex::new((Vec::new(), HashMap::new())), errors: Mutex::new(Vec::new()) })
    }

    pub fn add(&self, combo: &str, cb: impl Fn() + Send + Sync + 'static) -> Result<(), String> {
        let (mods, vk) = parse_combo(combo)?;
        let mut g = self.inner.lock_safe();
        g.0.push(Binding { combo: combo.to_string(), mods, vk, cb: Arc::new(cb) });
        g.1.insert(combo.to_string(), true); // touche déjà enfoncée à l'ajout : pas d'action
        Ok(())
    }

    pub fn clear(&self) {
        let mut g = self.inner.lock_safe();
        g.0.clear();
        g.1.clear();
    }

    pub fn poll_once(&self) {
        let (fire, ) = {
            let mut g = self.inner.lock_safe();
            if g.0.is_empty() {
                return;
            }
            let mut mods_now: Mods =
                MOD_VKS.iter().filter(|(_, vks)| vks.iter().any(|&v| self.state.is_down(v))).map(|(m, _)| *m).collect();
            mods_now.extend(self.state.hook_mods());
            let mut main_now: HashMap<u16, bool> = HashMap::new();
            for b in &g.0 {
                main_now.entry(b.vk).or_insert_with(|| self.state.is_down(b.vk));
            }
            let mut fire: Vec<(String, Callback)> = Vec::new();
            let (bindings, down_map) = &mut *g;
            for b in bindings.iter() {
                let down = main_now[&b.vk];
                if down && !down_map.get(&b.combo).copied().unwrap_or(false) && b.mods == mods_now {
                    fire.push((b.combo.clone(), b.cb.clone()));
                }
                down_map.insert(b.combo.clone(), down);
            }
            (fire,)
        };
        for (combo, cb) in fire {
            // une action en erreur ne coupe jamais les raccourcis
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb())).is_err() {
                self.errors.lock_safe().push(format!("{combo} : erreur"));
                eprintln!("Raccourci {combo} : erreur");
            }
        }
    }

    /// Lance la lecture du clavier dans un fil dédié.
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("raccourcis".into())
            .spawn(move || loop {
                me.poll_once();
                std::thread::sleep(HOTKEY_POLL);
            })
            .expect("fil des raccourcis");
    }
}

/// Modificateurs notés par un hook bas niveau : un « enfoncé » vieux de plus de FRESH sans
/// répétition est ignoré (relâchement manqué).
#[derive(Default)]
pub struct ModifierTracker {
    last: Mutex<HashMap<u16, (bool, Instant)>>,
}

impl ModifierTracker {
    pub const FRESH: Duration = Duration::from_millis(1200);

    fn name(vk: u16) -> Option<&'static str> {
        MOD_VKS.iter().find(|(_, vks)| vks.contains(&vk)).map(|(m, _)| *m)
    }

    pub fn event(&self, vk: u16, down: bool, t: Instant) {
        if Self::name(vk).is_some() {
            self.last.lock_safe().insert(vk, (down, t));
        }
    }

    pub fn mods(&self, now: Instant) -> Mods {
        self.last
            .lock_safe()
            .iter()
            .filter(|(_, (down, t))| *down && now.duration_since(*t) < Self::FRESH)
            .filter_map(|(vk, _)| Self::name(*vk))
            .collect()
    }
}

/// Choix d'un nouveau raccourci en cours : les raccourcis globaux sont suspendus, mais
/// jamais plus de [`CaptureState::MAX`] (fenêtre quittée sans appuyer sur une touche :
/// F1 / F3 ne doivent pas rester coupés sans prévenir).
#[derive(Default)]
pub struct CaptureState {
    since: Mutex<Option<Instant>>,
}

impl CaptureState {
    pub const MAX: Duration = Duration::from_secs(20);

    pub fn begin(&self, now: Instant) {
        *self.since.lock_safe() = Some(now);
    }

    pub fn end(&self) {
        *self.since.lock_safe() = None;
    }

    /// Capture en cours à l'instant `now` ? Passé le délai, elle est abandonnée.
    pub fn active(&self, now: Instant) -> bool {
        let mut since = self.since.lock_safe();
        match *since {
            Some(t) if now.saturating_duration_since(t) < Self::MAX => true,
            Some(_) => {
                *since = None;
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn capture_suspends_hotkeys_for_a_limited_time() {
        let c = CaptureState::default();
        let t0 = Instant::now();
        assert!(!c.active(t0));
        c.begin(t0);
        assert!(c.active(t0 + Duration::from_secs(1)));
        c.end();
        assert!(!c.active(t0 + Duration::from_secs(1)));
        c.begin(t0);
        assert!(!c.active(t0 + CaptureState::MAX), "abandonnée passé le délai");
        assert!(!c.active(t0), "et le reste ensuite");
    }

    #[derive(Default)]
    struct Fake(Mutex<BTreeSet<u16>>);
    impl KeyState for Fake {
        fn is_down(&self, vk: u16) -> bool {
            self.0.lock_safe().contains(&vk)
        }
    }

    #[test]
    fn combos_parse() {
        assert_eq!(parse_combo("ctrl+alt+f12").unwrap(), ([("alt"), ("ctrl")].into_iter().collect(), 0x7B));
        assert_eq!(parse_combo("F1").unwrap().1, 0x70);
        assert!(parse_combo("ctrl+").is_err());
        assert!(parse_combo("ctrl+alt").is_err());
        assert!(parse_combo("hyper+f1").is_err());
    }

    #[test]
    fn exact_modifiers_and_edge_trigger() {
        let st = Arc::new(Fake::default());
        let p = HotkeyPoller::new(st.clone());
        let (f3, cf3) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (a, b) = (f3.clone(), cf3.clone());
        p.add("f3", move || {
            a.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        p.add("ctrl+f3", move || {
            b.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        p.poll_once();
        st.0.lock_safe().extend([0x11, 0x72]);
        p.poll_once();
        p.poll_once(); // touche tenue : une seule action
        assert_eq!((f3.load(Ordering::SeqCst), cf3.load(Ordering::SeqCst)), (0, 1));
        st.0.lock_safe().clear();
        p.poll_once();
        st.0.lock_safe().insert(0x72);
        p.poll_once();
        assert_eq!((f3.load(Ordering::SeqCst), cf3.load(Ordering::SeqCst)), (1, 1));
    }

    #[test]
    fn stale_modifier_is_ignored() {
        let t = ModifierTracker::default();
        let t0 = Instant::now();
        t.event(0xA2, true, t0);
        assert!(t.mods(t0).contains("ctrl"));
        assert!(t.mods(t0 + Duration::from_secs(2)).is_empty());
    }
}
