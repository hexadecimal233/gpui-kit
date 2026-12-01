use std::f32::consts::TAU;

use gpui::{
    App, Bounds, Entity, IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, canvas, point, prelude::FluentBuilder as _, px,
};
use gpui_base::Knob as BaseKnob;
pub use gpui_base::{KnobEvent, KnobState};

use crate::{
    ActiveTheme, Sizable, Size, StyledExt,
    plot::shape::{Arc, ArcData},
};

/// A full circle with a hairline gap, so its start and end points differ.
const FULL_SWEEP: f32 = TAU - 0.001;

/// Visual treatment of a [`Knob`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KnobVariant {
    /// An arc track, the progress arc, and a pointer.
    #[default]
    Default,
    /// The progress arc and a pointer, without a track or body.
    Minimal,
    /// An arc track with tick marks, the progress arc, and a pointer.
    Ticks,
}

/// A knob element.
#[derive(IntoElement)]
pub struct Knob {
    state: Entity<KnobState>,
    style: StyleRefinement,
    variant: KnobVariant,
    size: Size,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    start_angle: f32,
    end_angle: f32,
    tab_stop: bool,
    tab_index: isize,
}

impl Knob {
    /// Create a new [`Knob`] bound to the [`KnobState`].
    pub fn new(state: &Entity<KnobState>) -> Self {
        Self {
            state: state.clone(),
            style: StyleRefinement::default(),
            variant: KnobVariant::default(),
            size: Size::Medium,
            disabled: false,
            accessibility_label: None,
            start_angle: -135.,
            end_angle: 135.,
            tab_stop: true,
            tab_index: 0,
        }
    }

    /// Set the visual treatment, default: [`KnobVariant::Default`].
    pub fn variant(mut self, variant: KnobVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Set where the value starts, in degrees from 12 o'clock clockwise.
    ///
    /// Default: -135.
    pub fn start_angle(mut self, degrees: f32) -> Self {
        self.start_angle = degrees;
        self
    }

    /// Set where the value ends, in degrees from 12 o'clock clockwise.
    ///
    /// Default: 135.
    pub fn end_angle(mut self, degrees: f32) -> Self {
        self.end_angle = degrees;
        self
    }

    /// Set both ends of the sweep, in degrees from 12 o'clock clockwise.
    pub fn angles(mut self, start: f32, end: f32) -> Self {
        self.start_angle = start;
        self.end_angle = end;
        self
    }

    /// Set the disabled state, default: false.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the label exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set the tab stop, default: true.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Set the tab index, default: 0.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }
}

impl Sizable for Knob {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Knob {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Knob {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity_id = self.state.entity_id();
        let focus_handle = window
            .use_keyed_state(("knob-focus", entity_id), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus_handle.is_focused(window);
        let percentage = self.state.read(cx).percentage();

        let diameter = match self.size {
            Size::Size(size) => size.as_f32(),
            Size::XSmall => 28.,
            Size::Small => 34.,
            Size::Medium => 42.,
            Size::Large => 52.,
        };

        let tone = if self.disabled { 0.4 } else { 1.0 };
        let primary = cx.theme().primary.opacity(tone);
        let foreground = cx.theme().foreground.opacity(tone);
        let track = cx.theme().border.opacity(tone);
        let tick = cx.theme().muted_foreground.opacity(tone);
        let body = cx.theme().muted.opacity(tone);
        let ring = cx.theme().ring.opacity(0.5);

        let start = self.start_angle.to_radians();
        let end = self.end_angle.to_radians();
        let sweep = end - start;
        let current = start + sweep * percentage;
        let variant = self.variant;

        let canvas = canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                let center = point(
                    bounds.origin.x + bounds.size.width / 2.,
                    bounds.origin.y + bounds.size.height / 2.,
                );
                let diameter = bounds.size.width.min(bounds.size.height).as_f32();
                let radius = diameter / 2.;
                let track_width = (diameter * 0.08).clamp(2., 6.);
                let outer = (radius - 1.).max(0.);
                let track_inner = (outer - track_width).max(0.);
                let body_radius = (track_inner - 4.).max(0.);
                let indicator_width = (diameter * 0.035).clamp(1.5, 2.5);

                let arc =
                    |inner: f32, outer: f32| Arc::new().inner_radius(inner).outer_radius(outer);

                if variant != KnobVariant::Minimal && body_radius > 0. {
                    arc(0., body_radius).paint(
                        &ArcData::new(&(), 0, 0., 0., FULL_SWEEP),
                        body,
                        &bounds,
                        window,
                    );
                }

                if variant != KnobVariant::Minimal {
                    arc(track_inner, outer).paint(
                        &ArcData::new(&(), 0, 0., start, end),
                        track,
                        &bounds,
                        window,
                    );
                }

                if variant == KnobVariant::Ticks {
                    let count = 11;
                    let mut builder = PathBuilder::stroke(px(1.));
                    for index in 0..count {
                        let t = index as f32 / (count - 1) as f32;
                        let angle = start + sweep * t;
                        let inner = (outer - track_width - 3.).max(0.);
                        let outer_tick = (inner - 3.).max(0.);
                        let from = point(
                            center.x + px(inner * angle.sin()),
                            center.y - px(inner * angle.cos()),
                        );
                        let to = point(
                            center.x + px(outer_tick * angle.sin()),
                            center.y - px(outer_tick * angle.cos()),
                        );
                        builder.move_to(from);
                        builder.line_to(to);
                    }
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, tick);
                    }
                }

                if percentage > 0. {
                    arc(track_inner, outer).paint(
                        &ArcData::new(&(), 0, 0., start, current),
                        primary,
                        &bounds,
                        window,
                    );
                }

                let inner = (body_radius * 0.3).max(0.);
                let from = point(
                    center.x + px(inner * current.sin()),
                    center.y - px(inner * current.cos()),
                );
                let to = point(
                    center.x + px(outer * current.sin()),
                    center.y - px(outer * current.cos()),
                );
                let mut builder = PathBuilder::stroke(px(indicator_width));
                builder.move_to(from);
                builder.line_to(to);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, foreground);
                }

                if focused {
                    arc((radius - 0.5).max(0.), radius).paint(
                        &ArcData::new(&(), 0, 0., 0., FULL_SWEEP),
                        ring,
                        &bounds,
                        window,
                    );
                }
            },
        )
        .absolute()
        .size_full();

        BaseKnob::new(&self.state)
            .disabled(self.disabled)
            .when(!self.disabled || focused, |this| {
                this.track_focus(
                    &focus_handle
                        .tab_index(self.tab_index)
                        .tab_stop(self.tab_stop && !self.disabled),
                )
            })
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .relative()
            .w(px(diameter))
            .h(px(diameter))
            .refine_style(&self.style)
            .child(canvas)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Context, Render, TestAppContext, div, px};

    use super::*;

    struct Harness {
        state: Entity<KnobState>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size(px(80.)).child(Knob::new(&self.state).large())
        }
    }

    #[gpui::test]
    fn knob_paints(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let state = cx.new(|_| KnobState::new().min(-1.).max(1.).default_value(0.));
        let (_, cx) = cx.add_window_view(move |_, _| Harness { state });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}
