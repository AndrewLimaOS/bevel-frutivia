//! Scoped measurements for the drawing code. A label is one construction of an item's
//! name or tile text. Repeats count. Cached rectangle lookups, individual glyphs and
//! auxiliary Details columns do not.
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! {
    static LABELS: Cell<Option<u64>> = const { Cell::new(None) };
    static BAR_LAYOUT: Cell<Option<Duration>> = const { Cell::new(None) };
}

#[inline]
pub(crate) fn label() {
    if let Some(n) = LABELS.get() {
        LABELS.set(Some(n + 1));
    }
}

/// A per-thread scope. A nested message loop can count its own events without counting them
/// twice in the enclosing event. Dropping the guard also restores the counter on unwind.
pub struct LabelCount {
    previous: Option<u64>,
    thread: PhantomData<Rc<()>>,
}

impl LabelCount {
    pub fn begin() -> Self {
        Self { previous: LABELS.replace(Some(0)), thread: PhantomData }
    }

    pub fn finish(self) -> u64 {
        LABELS.get().unwrap_or(0)
    }
}

impl Drop for LabelCount {
    fn drop(&mut self) {
        LABELS.set(self.previous);
    }
}

pub fn count_labels<R>(run: impl FnOnce() -> R) -> (R, u64) {
    let count = LabelCount::begin();
    (run(), count.finish())
}

/// Some looks compute positions several times in one paint. Total just those passes
/// for this frame, so they can be separated from the drawing without changing its order.
pub struct BarLayoutTime(Option<Duration>, PhantomData<Rc<()>>);

impl BarLayoutTime {
    pub fn begin() -> Self {
        Self(BAR_LAYOUT.replace(Some(Duration::ZERO)), PhantomData)
    }

    pub fn finish(self) -> Duration {
        BAR_LAYOUT.get().unwrap_or_default()
    }
}

impl Drop for BarLayoutTime {
    fn drop(&mut self) {
        BAR_LAYOUT.set(self.0);
    }
}

pub(crate) struct LayoutPass(Instant);

pub(crate) fn layout_pass() -> Option<LayoutPass> {
    BAR_LAYOUT.get().map(|_| LayoutPass(Instant::now()))
}

impl Drop for LayoutPass {
    fn drop(&mut self) {
        BAR_LAYOUT.set(BAR_LAYOUT.get().map(|total| total + self.0.elapsed()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_scope_is_per_frame_and_off_by_default() {
        assert!(layout_pass().is_none());
        let frame = BarLayoutTime::begin();
        assert!(layout_pass().is_some());
        // Stand in for two completed passes and a nested paint.
        BAR_LAYOUT.set(Some(Duration::from_micros(7)));
        let inner = BarLayoutTime::begin();
        assert_eq!(inner.finish(), Duration::ZERO);
        assert_eq!(frame.finish(), Duration::from_micros(7));
        assert!(layout_pass().is_none());
    }

    #[test]
    fn counts_only_the_current_operation() {
        label();
        let (nested, outer) = count_labels(|| {
            label();
            let (_, n) = count_labels(label);
            label();
            n
        });
        assert_eq!((nested, outer), (1, 2));
        assert_eq!(LABELS.get(), None);
        assert_eq!(count_labels(|| ()).1, 0);
    }
}
