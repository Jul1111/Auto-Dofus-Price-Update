//! Verrous qui survivent à une panique.
//!
//! Le fil des actions rattrape les paniques (`catch_unwind`) pour que l'outil continue. Mais un
//! `Mutex` std tenu pendant la panique reste « empoisonné » : avec `lock().unwrap()`, chaque
//! appel suivant paniquerait à son tour, et `try_lock().ok()` répondrait « occupé » pour
//! toujours. Les données gardées ici restent cohérentes (réglages, compteurs, caches) : on
//! reprend simplement le verrou.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

pub trait LockExt<T: ?Sized> {
    /// `lock()` qui ignore l'empoisonnement.
    fn lock_safe(&self) -> MutexGuard<'_, T>;
    /// `try_lock()` qui ignore l'empoisonnement : `None` seulement si le verrou est pris.
    fn try_lock_safe(&self) -> Option<MutexGuard<'_, T>>;
}

impl<T: ?Sized> LockExt<T> for Mutex<T> {
    fn lock_safe(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn try_lock_safe(&self) -> Option<MutexGuard<'_, T>> {
        match self.try_lock() {
            Ok(g) => Some(g),
            Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn poisoned() -> Arc<Mutex<i32>> {
        let m = Arc::new(Mutex::new(1));
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _g = m2.lock_safe();
            panic!("panique volontaire, verrou tenu");
        })
        .join();
        assert!(m.is_poisoned());
        m
    }

    #[test]
    fn poisoned_lock_is_still_usable() {
        let m = poisoned();
        *m.lock_safe() += 1;
        assert_eq!(*m.lock_safe(), 2);
        assert!(m.try_lock_safe().is_some(), "verrou empoisonné mais libre : pas « occupé »");
    }

    #[test]
    fn held_lock_is_reported_busy() {
        let m = Mutex::new(());
        let _g = m.lock_safe();
        assert!(m.try_lock_safe().is_none());
    }
}
