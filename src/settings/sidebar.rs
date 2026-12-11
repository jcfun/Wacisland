//! Fixed-size, event-driven navigation drag state. No worker or idle polling.
use crate::widgets::FeatureItem;

pub(super) const TOP: f32 = 311.0;
pub(super) const STEP: f32 = 33.0;
const COUNT: usize = FeatureItem::COUNT;

pub(super) struct Sidebar {
    pub order: Vec<FeatureItem>,
    pub y: [f32; COUNT],
    pub floating: Option<FeatureItem>,
    pub dragging: bool,
    pub lift: f32,
    grab: f32,
}

impl Sidebar {
    pub fn new(order: &[FeatureItem]) -> Self {
        let mut normalized = Vec::with_capacity(COUNT);
        for item in order.iter().copied().chain(FeatureItem::ALL) {
            if !normalized.contains(&item) {
                normalized.push(item);
            }
        }
        let mut y = [0.0; COUNT];
        for (i, item) in normalized.iter().enumerate() {
            y[item.index()] = TOP + i as f32 * STEP;
        }
        Self {
            order: normalized,
            y,
            floating: None,
            dragging: false,
            lift: 0.0,
            grab: 0.0,
        }
    }

    pub fn begin(&mut self, item: FeatureItem, pointer: f32) {
        self.floating = Some(item);
        self.dragging = true;
        self.grab = pointer - self.y[item.index()];
    }

    pub fn move_to(&mut self, pointer: f32) {
        let Some(item) = self.floating.filter(|_| self.dragging) else {
            return;
        };
        let y = (pointer - self.grab).clamp(TOP, TOP + (COUNT - 1) as f32 * STEP);
        self.y[item.index()] = y;
        let slot = ((y - TOP) / STEP).round() as usize;
        let old = self.order.iter().position(|&i| i == item).unwrap();
        if old != slot {
            self.order.remove(old);
            self.order.insert(slot, item);
        }
    }

    pub fn finish(&mut self) {
        self.dragging = false;
    }

    pub fn cancel(&mut self, saved: &[FeatureItem]) {
        self.order = Self::new(saved).order;
        self.finish();
    }

    /// Exponential easing is frame-rate independent and cannot overshoot.
    pub fn advance(&mut self, dt: f32) -> bool {
        let t = 1.0 - (-24.0 * dt.clamp(0.0, 0.05)).exp();
        let mut moving = false;
        for (slot, item) in self.order.iter().enumerate() {
            if self.dragging && self.floating == Some(*item) {
                continue;
            }
            let target = TOP + slot as f32 * STEP;
            let y = &mut self.y[item.index()];
            *y += (target - *y) * t;
            if (target - *y).abs() < 0.05 {
                *y = target;
            } else {
                moving = true;
            }
        }
        let target = if self.dragging { 1.0 } else { 0.0 };
        self.lift += (target - self.lift) * t;
        if (target - self.lift).abs() < 0.005 {
            self.lift = target;
        } else {
            moving = true;
        }
        if !moving && !self.dragging {
            self.floating = None;
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::WidgetKind as K;

    #[test]
    fn drag_crosses_multiple_slots_and_settles_without_overshoot() {
        let mut s = Sidebar::new(&FeatureItem::ALL);
        s.begin(FeatureItem::Widget(K::Resource), TOP + 12.0);
        s.move_to(10000.0);
        assert_eq!(
            s.order,
            [
                FeatureItem::Widget(K::Calendar),
                FeatureItem::Widget(K::Weather),
                FeatureItem::Widget(K::Network),
                FeatureItem::Widget(K::Battery),
                FeatureItem::Widget(K::Clipboard),
                FeatureItem::Primary,
                FeatureItem::Widget(K::Resource)
            ]
        );
        assert_eq!(s.y[0], TOP + 6.0 * STEP);
        s.advance(1.0 / 60.0);
        assert!(s.y[1] > TOP + 2.0 * STEP && s.y[1] < TOP + 3.0 * STEP);
        s.finish();
        for _ in 0..120 {
            s.advance(1.0 / 60.0);
        }
        assert!(!s.advance(1.0 / 60.0));
        assert!(s.floating.is_none());
        assert_eq!(s.y[1], TOP + 2.0 * STEP);
    }

    #[test]
    fn cancel_restores_saved_order_and_normalizes_missing_entries() {
        let mut s = Sidebar::new(&[
            FeatureItem::Widget(K::Weather),
            FeatureItem::Widget(K::Weather),
        ]);
        assert_eq!(
            s.order,
            [
                FeatureItem::Widget(K::Weather),
                FeatureItem::Widget(K::Calendar),
                FeatureItem::Widget(K::Resource),
                FeatureItem::Widget(K::Network),
                FeatureItem::Widget(K::Battery),
                FeatureItem::Widget(K::Clipboard),
                FeatureItem::Primary
            ]
        );
        s.begin(FeatureItem::Widget(K::Weather), TOP);
        s.move_to(TOP + 2.0 * STEP);
        s.cancel(&[FeatureItem::Widget(K::Weather)]);
        assert_eq!(s.order[0], FeatureItem::Widget(K::Weather));
        assert!(!s.dragging);
    }
}
