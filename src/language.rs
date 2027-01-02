// The desktop, tray, notifications and workers share the saved language.
// Unit tests run several independent UI sessions in parallel.
#[cfg(not(test))]
static ENGLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
thread_local! {static ENGLISH: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};}

pub fn set(english: bool) {
    #[cfg(not(test))]
    ENGLISH.store(english, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    ENGLISH.set(english);
}
pub fn english() -> bool {
    #[cfg(not(test))]
    {
        ENGLISH.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        ENGLISH.get()
    }
}

macro_rules! tr {
    ($vi:literal, $en:literal $(,)?) => {
        if $crate::language::english() {
            $en
        } else {
            $vi
        }
    };
}
macro_rules! tr_format {
    ($vi:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::language::english() {
            format!($en $(, $arg)*)
        } else {
            format!($vi $(, $arg)*)
        }
    };
}
