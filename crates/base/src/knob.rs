use gpui::{
    AccessibleAction, AnyElement, App, AppContext as _, ClickEvent, Context, Div, DragMoveEvent,
    Empty, Entity, EntityId, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Render, RenderOnce, Role, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, accesskit::ActionData, div, prelude::FluentBuilder as _,
};

use crate::{
    TestSupportExt as _, ValueMapping,
    a11y_disabled::A11yDisabledExt as _,
    slider::{is_step, snap_to_step},
};

const PAGE_STEPS: f32 = 10.;
const DRAG_PIXELS: f32 = 200.;
const FINE_DRAG: f32 = 0.1;
const COARSE_DRAG: f32 = 4.;

/// Events emitted by [`KnobState`].
pub enum KnobEvent {
    /// Emitted while the value changes.
    Change(f32),
    /// Emitted when a drag, key, or accessibility adjustment settles.
    Release(f32),
}

/// State of a [`Knob`].
pub struct KnobState {
    min: f32,
    max: f32,
    step: f32,
    value: f32,
    default_value: f32,
    percentage: f32,
    mapping: ValueMapping,
    detents: Vec<f32>,
    detent_threshold: f32,
    dragging: bool,
    drag_start: Option<Point<Pixels>>,
    drag_percentage: f32,
}

impl KnobState {
    /// Create a new [`KnobState`].
    pub fn new() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value: 0.0,
            default_value: 0.0,
            percentage: 0.0,
            mapping: ValueMapping::default(),
            detents: Vec::new(),
            detent_threshold: 0.01,
            dragging: false,
            drag_start: None,
            drag_percentage: 0.0,
        }
    }

    /// Set the minimum value, default: 0.0
    pub fn min(mut self, min: f32) -> Self {
        if self.mapping.is_logarithmic() {
            assert!(
                min > 0.0,
                "`min` must be greater than 0 for a logarithmic mapping"
            );
            assert!(
                min < self.max,
                "`min` must be less than `max` for a logarithmic mapping"
            );
        }
        self.min = min;
        self.update_percentage();
        self
    }

    /// Set the maximum value, default: 100.0
    pub fn max(mut self, max: f32) -> Self {
        if self.mapping.is_logarithmic() {
            assert!(
                max > self.min,
                "`max` must be greater than `min` for a logarithmic mapping"
            );
        }
        self.max = max;
        self.update_percentage();
        self
    }

    /// Set the step value, default: 1.0
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Set the value used by double click to reset, default: 0.0
    pub fn default_value(mut self, value: f32) -> Self {
        self.value = value;
        self.default_value = value;
        self.update_percentage();
        self
    }

    /// Set the value mapping, default: [`ValueMapping::Linear`].
    pub fn mapping(mut self, mapping: impl Into<ValueMapping>) -> Self {
        let mapping = mapping.into();
        if mapping.is_logarithmic() {
            assert!(
                self.min > 0.0,
                "`min` must be greater than 0 for a logarithmic mapping"
            );
            assert!(
                self.max > self.min,
                "`max` must be greater than `min` for a logarithmic mapping"
            );
        }
        self.mapping = mapping;
        self.update_percentage();
        self
    }

    /// Set values that pull the knob when the pointer is close on the track.
    pub fn detents(mut self, detents: impl IntoIterator<Item = f32>) -> Self {
        self.detents = detents
            .into_iter()
            .filter(|value| value.is_finite())
            .collect();
        self
    }

    /// Set the normalized distance within which a detent pulls, default: 0.01.
    pub fn detent_threshold(mut self, threshold: f32) -> Self {
        self.detent_threshold = threshold.max(0.0);
        self
    }

    /// Set the value.
    pub fn set_value(&mut self, value: f32, _: &mut Window, cx: &mut Context<Self>) {
        self.value = value.min(self.max).max(self.min);
        self.update_percentage();
        cx.notify();
    }

    /// Get the value.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Get the minimum value.
    pub fn min_value(&self) -> f32 {
        self.min
    }

    /// Get the maximum value.
    pub fn max_value(&self) -> f32 {
        self.max
    }

    /// Get the step value.
    pub fn step_value(&self) -> f32 {
        self.step
    }

    /// The amount an assistive technology's Increment and Decrement move, and
    /// the step reported to it: the step, or a hundredth of the range for a
    /// continuous knob.
    pub fn accessibility_step(&self) -> f32 {
        if is_step(self.step) {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }

    /// The current position as a fraction of the range.
    #[doc(hidden)]
    pub fn percentage(&self) -> f32 {
        self.percentage
    }

    fn update_percentage(&mut self) {
        let value = self.value.min(self.max).max(self.min);
        self.percentage = self
            .mapping
            .percentage_at(value, self.min, self.max)
            .clamp(0.0, 1.0);
    }

    fn advance(&mut self, delta: f32, cx: &mut Context<Self>) {
        if !self.value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.min > self.max
        {
            return;
        }
        let value = snap_to_step(self.value + delta, self.min, self.max, self.step);
        self.commit_value(value, cx, true);
    }

    fn handle_accessibility_set_value(
        &mut self,
        data: Option<&ActionData>,
        cx: &mut Context<Self>,
    ) {
        let Some(ActionData::NumericValue(target)) = data else {
            return;
        };
        if !target.is_finite() {
            return;
        }
        let value = snap_to_step(*target as f32, self.min, self.max, self.step);
        self.commit_value(value, cx, true);
    }

    fn commit_value(&mut self, value: f32, cx: &mut Context<Self>, release: bool) {
        if !value.is_finite() {
            return;
        }
        let value = value.min(self.max).max(self.min);
        if value != self.value {
            self.value = value;
            self.update_percentage();
            cx.emit(KnobEvent::Change(value));
            if release {
                cx.emit(KnobEvent::Release(value));
            }
            cx.notify();
        }
    }

    fn begin_drag(&mut self, position: Point<Pixels>) {
        self.dragging = true;
        self.drag_start = Some(position);
        self.drag_percentage = self.percentage;
    }

    fn drag_to(&mut self, position: Point<Pixels>, modifiers: Modifiers, cx: &mut Context<Self>) {
        let Some(start) = self.drag_start else {
            return;
        };
        let delta = ((position.x - start.x) + (start.y - position.y)).as_f32() / DRAG_PIXELS;
        let factor = if modifiers.shift {
            FINE_DRAG
        } else if modifiers.platform || modifiers.control {
            COARSE_DRAG
        } else {
            1.0
        };
        let percentage = (self.drag_percentage + delta * factor).clamp(0.0, 1.0);
        let value = self.mapping.value_at(percentage, self.min, self.max);
        let value = snap_to_step(value, self.min, self.max, self.step);
        let value = self.snap_to_detent(percentage, value);
        self.commit_value(value, cx, false);
    }

    fn snap_to_detent(&self, percentage: f32, value: f32) -> f32 {
        if self.detent_threshold <= 0.0 || !self.detent_threshold.is_finite() {
            return value;
        }
        let mut best: Option<(f32, f32)> = None;
        for detent in &self.detents {
            if !detent.is_finite() || *detent < self.min || *detent > self.max {
                continue;
            }
            let detent_percentage = self.mapping.percentage_at(*detent, self.min, self.max);
            let distance = (detent_percentage - percentage).abs();
            if distance <= self.detent_threshold && best.map_or(true, |(best, _)| distance < best) {
                best = Some((distance, *detent));
            }
        }
        best.map_or(value, |(_, detent)| detent)
    }

    fn handle_release(&mut self, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        self.drag_start = None;
        cx.emit(KnobEvent::Release(self.value));
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.commit_value(self.default_value, cx, true);
    }
}

impl Default for KnobState {
    fn default() -> Self {
        Self::new()
    }
}

impl EventEmitter<KnobEvent> for KnobState {}

#[derive(Clone)]
struct DragKnob(EntityId);

impl Render for DragKnob {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// An unstyled knob behavior root.
///
/// Applications provide the arc, track, and indicator presentation as children.
#[derive(IntoElement)]
pub struct Knob {
    state: Entity<KnobState>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    focus: Option<FocusHandle>,
    base: Div,
    children: Vec<AnyElement>,
}

impl Knob {
    /// Create a new [`Knob`] bound to the [`KnobState`].
    pub fn new(state: &Entity<KnobState>) -> Self {
        Self {
            state: state.clone(),
            disabled: false,
            accessibility_label: None,
            focus: None,
            base: div(),
            children: Vec::new(),
        }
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

    /// Make the knob's accessibility node focusable with `focus`.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
}

impl ParentElement for Knob {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Knob {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Knob {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity_id = self.state.entity_id();
        let state = self.state.read(cx);
        let knob_state = self.state.clone();
        let knob_focus = self.focus.clone();

        self.base
            .id(("knob", entity_id))
            .test_support()
            .when_some(knob_focus.clone(), |this, focus| this.track_focus(&focus))
            .role(Role::Slider)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .aria_numeric_value(state.value() as f64)
            .aria_min_numeric_value(state.min_value() as f64)
            .aria_max_numeric_value(state.max_value() as f64)
            .aria_numeric_value_step(state.accessibility_step() as f64)
            .when(!self.disabled, |this| {
                this.on_a11y_action(AccessibleAction::Increment, {
                    let state = knob_state.clone();
                    move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.advance(state.accessibility_step(), cx);
                        });
                    }
                })
                .on_a11y_action(AccessibleAction::Decrement, {
                    let state = knob_state.clone();
                    move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.advance(-state.accessibility_step(), cx);
                        });
                    }
                })
                .on_a11y_action(AccessibleAction::SetValue, {
                    let state = knob_state.clone();
                    move |data, _, cx| {
                        state.update(cx, |state, cx| {
                            state.handle_accessibility_set_value(data, cx);
                        });
                    }
                })
                .on_key_down({
                    let state = knob_state.clone();
                    move |event: &KeyDownEvent, _, cx| {
                        state.update(cx, |state, cx| {
                            let step = state.accessibility_step();
                            let range = state.max - state.min;
                            let Some(delta) = knob_key_delta(&event.keystroke, step, range) else {
                                return;
                            };
                            state.advance(delta, cx);
                            cx.stop_propagation();
                        });
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let state = knob_state.clone();
                    let focus = knob_focus.clone();
                    move |event: &MouseDownEvent, window, cx| {
                        if let Some(focus) = &focus {
                            focus.focus(window, cx);
                        }
                        state.update(cx, |state, _| state.begin_drag(event.position));
                        cx.stop_propagation();
                    }
                })
                .on_drag(DragKnob(entity_id), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move(window.listener_for(
                    &self.state,
                    move |state, event: &DragMoveEvent<DragKnob>, _, cx| {
                        let DragKnob(id) = event.drag(cx);
                        if *id == entity_id {
                            state.drag_to(event.event.position, event.event.modifiers, cx);
                        }
                    },
                ))
                .on_click(
                    window.listener_for(&self.state, |state, event: &ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            state.reset(cx);
                        }
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    window.listener_for(&self.state, |state, _, _, cx| state.handle_release(cx)),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    window.listener_for(&self.state, |state, _, _, cx| state.handle_release(cx)),
                )
            })
            .children(self.children)
            .a11y_disabled(self.disabled)
    }
}

fn knob_key_delta(keystroke: &Keystroke, step: f32, range: f32) -> Option<f32> {
    if keystroke.modifiers.modified() {
        return None;
    }
    match keystroke.key.as_str() {
        "up" => Some(step),
        "right" => Some(step),
        "down" => Some(-step),
        "left" => Some(-step),
        "pageup" => Some(step * PAGE_STEPS),
        "pagedown" => Some(-step * PAGE_STEPS),
        "home" => Some(-range),
        "end" => Some(range),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentage_and_detents_follow_the_mapping() {
        let state = KnobState::new().min(0.).max(100.).default_value(50.);
        assert!((state.percentage() - 0.5).abs() < 0.0001);

        let state = state.detents([0., 50.]).detent_threshold(0.02);
        assert_eq!(state.snap_to_detent(0.505, 50.5), 50.);
        assert_eq!(state.snap_to_detent(0.2, 20.), 20.);
    }

    #[gpui::test]
    fn dragging_moves_the_value_by_pointer_distance(cx: &mut gpui::TestAppContext) {
        let state = cx.new(|_| KnobState::new().min(0.).max(100.).default_value(50.));
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.begin_drag(gpui::point(gpui::px(0.), gpui::px(0.)));
                state.drag_to(
                    gpui::point(gpui::px(100.), gpui::px(0.)),
                    Modifiers::default(),
                    cx,
                );
            });
        });
        cx.update(|cx| assert!((state.read(cx).value() - 100.).abs() < 0.0001));
    }

    #[gpui::test]
    fn keyboard_steps_the_knob(cx: &mut gpui::TestAppContext) {
        struct Focusable {
            state: Entity<KnobState>,
            focus: FocusHandle,
        }

        impl Render for Focusable {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Knob::new(&self.state).track_focus(&self.focus)
            }
        }

        let (view, cx) = cx.add_window_view(|_, cx| Focusable {
            state: cx.new(|_| {
                KnobState::new()
                    .min(-24.)
                    .max(24.)
                    .step(0.1)
                    .default_value(0.)
            }),
            focus: cx.focus_handle(),
        });
        cx.update(|window, cx| {
            view.read(cx).focus.clone().focus(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("right");
        cx.update(|_, cx| {
            assert!((view.read(cx).state.read(cx).value() - 0.1).abs() < 0.0001);
        });
    }

    #[gpui::test]
    fn pointer_drag_steps_the_knob(cx: &mut gpui::TestAppContext) {
        struct Harness {
            state: Entity<KnobState>,
        }

        impl Render for Harness {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size(gpui::px(80.))
                    .child(Knob::new(&self.state).size(gpui::px(80.)))
            }
        }

        let state = cx.new(|_| KnobState::new().min(0.).max(100.).default_value(50.));
        let probe = state.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Harness { state });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_down(
            gpui::point(gpui::px(40.), gpui::px(40.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            gpui::point(gpui::px(60.), gpui::px(40.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            gpui::point(gpui::px(140.), gpui::px(40.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(
            gpui::point(gpui::px(140.), gpui::px(40.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|_, cx| assert!((probe.read(cx).value() - 100.).abs() < 0.0001));
    }
}
