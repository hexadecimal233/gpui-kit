use gpui_kit::component::{
    ActiveTheme, Sizable as _, h_flex,
    knob::{Knob, KnobEvent, KnobState, KnobVariant},
    v_flex,
};
use gpui_kit::*;

use crate::section;

pub struct KnobStory {
    default: Entity<KnobState>,
    minimal: Entity<KnobState>,
    ticks: Entity<KnobState>,
    small: Entity<KnobState>,
    large: Entity<KnobState>,
    wide: Entity<KnobState>,
    narrow: Entity<KnobState>,
    disabled: Entity<KnobState>,
    _subscriptions: Vec<Subscription>,
}

impl super::Story for KnobStory {
    fn title() -> &'static str {
        "Knob"
    }

    fn description() -> &'static str {
        "A rotary control with configurable sweep, arc track, and pointer."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn knob_state(cx: &mut App) -> Entity<KnobState> {
    cx.new(|_| {
        KnobState::new()
            .min(-24.)
            .max(24.)
            .step(0.1)
            .default_value(0.)
            .detents([0.])
    })
}

impl KnobStory {
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }

    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let default = knob_state(cx);
        let minimal = knob_state(cx);
        let ticks = knob_state(cx);
        let small = knob_state(cx);
        let large = knob_state(cx);
        let wide = knob_state(cx);
        let narrow = knob_state(cx);
        let disabled = knob_state(cx);

        let mut subscriptions = Vec::new();
        for knob in [
            &default, &minimal, &ticks, &small, &large, &wide, &narrow, &disabled,
        ] {
            subscriptions.push(cx.subscribe(knob, |_this, _, _: &KnobEvent, cx| {
                cx.notify();
            }));
        }

        Self {
            default,
            minimal,
            ticks,
            small,
            large,
            wide,
            narrow,
            disabled,
            _subscriptions: subscriptions,
        }
    }
}

impl Render for KnobStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .items_center()
            .gap_3()
            .child(
                section("Variants")
                    .description("Three arc treatments over the same behavior.")
                    .w_128()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_10()
                            .items_start()
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Knob::new(&self.default).variant(KnobVariant::Default))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{:.1}", self.default.read(cx).value())),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Knob::new(&self.minimal).variant(KnobVariant::Minimal))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{:.1}", self.minimal.read(cx).value())),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Knob::new(&self.ticks).variant(KnobVariant::Ticks))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{:.1}", self.ticks.read(cx).value())),
                                    ),
                            ),
                    ),
            )
            .child(
                section("Sizes")
                    .description("The same control at xs, md, and lg.")
                    .w_128()
                    .items_center()
                    .child(
                        h_flex()
                            .items_end()
                            .gap_10()
                            .child(Knob::new(&self.small).small())
                            .child(Knob::new(&self.default))
                            .child(Knob::new(&self.large).large()),
                    ),
            )
            .child(
                section("Sweep")
                    .description("The visible range can be narrowed or widened.")
                    .w_128()
                    .items_center()
                    .child(
                        h_flex()
                            .items_start()
                            .gap_10()
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Knob::new(&self.narrow).angles(-90., 90.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("180°"),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(Knob::new(&self.wide).angles(-150., 150.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("300°"),
                                    ),
                            ),
                    ),
            )
            .child(
                section("Disabled")
                    .description("The track and pointer keep their geometry but stop responding.")
                    .w_128()
                    .items_center()
                    .child(
                        Knob::new(&self.disabled)
                            .disabled(true)
                            .accessibility_label("Disabled knob"),
                    ),
            )
    }
}
