//! Fixed-size, event-driven navigation drag state. No worker or idle polling.
//!
//! The custom build keeps a single Feature Zone list (including the synthetic
//! `Primary` / "歌词与待机" row) so it can be dragged to any position, while
//! absorbing upstream's grip-bar fade animation. Relay items (文件/剪贴板) live
//! in this same list: the separate "中转站" section was removed.
use crate::widgets::FeatureItem;

/// First row starts at the same offset below the "功能区" header that the
/// "Wacisland" section uses below its own header.
pub(super) const TOP: f32 = super::FEATURE_HEADER_Y + super::RAIL_HEADER_TO_ITEM;
pub(super) const STEP: f32 = 33.0;
pub(super) const ROW_H: f32 = 30.0;
const COUNT: usize = FeatureItem::COUNT;
const GRIP_FADE_DURATION: f32 = 0.2;

pub(super) struct Sidebar {
    pub order: Vec<FeatureItem>,
    pub y: [f32; COUNT],
    pub grip_alpha: [f32; COUNT],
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
            grip_alpha: [0.0; COUNT],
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
    /// Also drives the grip-bar fade when `hovered` matches a row.
    pub fn advance(&mut self, dt: f32, hovered: Option<FeatureItem>) -> bool {
        let clamped_dt = dt.clamp(0.0, 0.05);
        let t = 1.0 - (-24.0 * clamped_dt).exp();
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
        let fade_step = clamped_dt / GRIP_FADE_DURATION;
        for &item in &FeatureItem::ALL {
            let show_grip = hovered == Some(item) || (self.dragging && self.floating == Some(item));
            let target_alpha = if show_grip { 1.0 } else { 0.0 };
            let alpha = &mut self.grip_alpha[item.index()];
            if (*alpha - target_alpha).abs() <= fade_step + 0.0005 {
                *alpha = target_alpha;
            } else if *alpha < target_alpha {
                *alpha = (*alpha + fade_step).min(1.0);
                moving = true;
            } else {
                *alpha = (*alpha - fade_step).max(0.0);
                moving = true;
            }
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
        assert_eq!(s.order.last().copied(), Some(FeatureItem::Widget(K::Resource)));
        assert_eq!(s.y[K::Resource.index()], TOP + (COUNT - 1) as f32 * STEP);
        s.advance(1.0 / 60.0, None);
        s.finish();
        for _ in 0..120 {
            s.advance(1.0 / 60.0, None);
        }
        assert!(!s.advance(1.0 / 60.0, None));
        assert!(s.floating.is_none());
    }

    #[test]
    fn cancel_restores_saved_order_and_normalizes_missing_entries() {
        let mut s = Sidebar::new(&[
            FeatureItem::Widget(K::Weather),
            FeatureItem::Widget(K::Weather),
        ]);
        assert_eq!(s.order[0], FeatureItem::Widget(K::Weather));
        assert_eq!(s.order.len(), COUNT);
        s.begin(FeatureItem::Widget(K::Weather), TOP);
        s.move_to(TOP + 2.0 * STEP);
        s.cancel(&[FeatureItem::Widget(K::Weather)]);
        assert_eq!(s.order[0], FeatureItem::Widget(K::Weather));
        assert!(!s.dragging);
    }

    #[test]
    fn hover_grip_bar_fades_in_and_out_over_200ms() {
        let mut s = Sidebar::new(&FeatureItem::ALL);
        let item = FeatureItem::Widget(K::Weather);
        let idx = item.index();
        assert_eq!(s.grip_alpha[idx], 0.0);
        assert!(s.advance(0.05, Some(item)));
        assert!(s.advance(0.05, Some(item)));
        assert!((s.grip_alpha[idx] - 0.5).abs() < 0.01);
        s.advance(0.05, Some(item));
        assert!(!s.advance(0.05, Some(item)));
        assert_eq!(s.grip_alpha[idx], 1.0);
        assert!(s.advance(0.05, None));
        assert!((s.grip_alpha[idx] - 0.75).abs() < 0.01);
        s.advance(0.05, None);
        s.advance(0.05, None);
        assert!(!s.advance(0.05, None));
        assert_eq!(s.grip_alpha[idx], 0.0);
    }
}
