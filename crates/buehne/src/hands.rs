//! Two hands or controllers as rays: point, take, carry, let go, and when to buzz. It knows
//! no scene: that moves what `Touch::held` names.
//!
//! ```text
//!  Hand (pose, trigger, grip) ─► Hands::step ─► Touch: over, held (how far moved), buzz
//!                                    └─► Picker (what lies under the ray)
//! ```

use glam::{Affine3A, Quat, Vec3};

use crate::pick::{Hit, Picker, Ray, Role};
use crate::props::Id;

/// Radians a ray may miss a thing by and still take it: hands shake.
const SLACK: f32 = 0.015;
/// Seconds a hand is off a thing before coming back to it buzzes again: no rattle at an edge.
const AWAY: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Up,
    Down,
}

/// A hand as tracked, in the scene (`View::carry`): where it aims is -z of `turned`.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub at: Vec3,
    pub turned: Quat,
    /// Either of the two takes; both up lets go.
    pub trigger: Button,
    pub grip: Button,
}

/// The moments a controller should vibrate briefly.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Buzz {
    /// It came to point at a thing.
    Over,
    Taken,
    /// It let go, or the other hand took the thing over.
    Let,
}

#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub id: Id,
    /// How the hand has moved since it took the thing: where the thing was then, moved by
    /// this, is where it belongs now.
    pub moved: Affine3A,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    /// What an empty hand points at.
    pub over: Option<Hit>,
    pub held: Option<Held>,
    pub buzz: Option<Buzz>,
}

#[derive(Clone, Copy)]
struct State {
    button: Button,
    /// The thing, and the hand's pose turned back as it was when it took it.
    holds: Option<(Id, Affine3A)>,
    /// What it last buzzed at, and for how long it has pointed elsewhere.
    felt: Option<Id>,
    away: f32,
}

/// Unseen, a button counts as down: what is held down as a hand appears takes nothing.
impl Default for State {
    fn default() -> Self {
        Self {
            button: Button::Down,
            holds: None,
            felt: None,
            away: 0.0,
        }
    }
}

#[derive(Default)]
pub struct Hands {
    states: [State; 2],
}

impl Hand {
    fn ray(&self) -> Ray {
        Ray::new(self.at, self.turned * Vec3::NEG_Z)
    }

    fn pose(&self) -> Affine3A {
        Affine3A::from_rotation_translation(self.turned, self.at)
    }

    fn button(&self) -> Button {
        if self.trigger == Button::Down || self.grip == Button::Down {
            Button::Down
        } else {
            Button::Up
        }
    }
}

impl State {
    /// An empty hand that points at `over`: whether that is news to feel.
    fn feel(&mut self, over: Option<Id>, seconds: f32) -> Option<Buzz> {
        let Some(id) = over else {
            self.away += seconds;
            if self.away > AWAY {
                self.felt = None;
            }
            return None;
        };
        self.away = 0.0;
        (self.felt.replace(id) != Some(id)).then_some(Buzz::Over)
    }
}

impl Hands {
    /// A frame `seconds` long: left and right hand, None while one is not tracked (what it
    /// held is let go). `picker` and `role` say what there is to take, as for `Picker::pick`.
    pub fn step(
        &mut self,
        hands: [Option<Hand>; 2],
        picker: &Picker,
        role: impl Fn(u32) -> Role,
        seconds: f32,
    ) -> [Touch; 2] {
        let mut touches = [Touch::default(); 2];
        for (i, hand) in hands.into_iter().enumerate() {
            let Some(hand) = hand else {
                self.states[i] = State::default();
                continue;
            };
            let state = &mut self.states[i];
            let touch = &mut touches[i];
            let button = hand.button();
            let pressed = state.button == Button::Up && button == Button::Down;
            state.button = button;
            if button == Button::Up && state.holds.take().is_some() {
                touch.buzz = Some(Buzz::Let);
            }

            if state.holds.is_none() {
                touch.over = picker.pick(hand.ray(), SLACK, &role);
                let news = state.feel(touch.over.map(|hit| hit.id()), seconds);
                touch.buzz = touch.buzz.or(news);
            }
            let taken = touch.over.filter(|_| pressed).map(|hit| hit.id());
            if let Some(id) = taken {
                state.holds = Some((id, hand.pose().inverse()));
                (touch.over, touch.buzz) = (None, Some(Buzz::Taken));
            }
            touch.held = state.holds.map(|(id, from)| Held {
                id,
                moved: hand.pose() * from,
            });
            if let Some(id) = taken {
                self.yields(1 - i, id, &mut touches);
            }
        }
        touches
    }

    /// The thing `id` passes to the other hand: hand `from` has it no more.
    fn yields(&mut self, from: usize, id: Id, touches: &mut [Touch; 2]) {
        if self.states[from].holds.is_none_or(|held| held.0 != id) {
            return;
        }
        self.states[from].holds = None;
        touches[from].held = None;
        touches[from].buzz = Some(Buzz::Let);
    }
}
