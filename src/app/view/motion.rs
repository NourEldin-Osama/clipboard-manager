//! How the app's own things move: one curve for all of them, and glides
//! that forget what left the screen.

use std::collections::HashMap;

use eframe::egui::{self, Pos2};

/// The one curve of the app's motion: quick at first, then settling into
/// place, so a thing answers at once and stops softly. `t` and the result
/// run from 0 to 1.
pub(crate) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(5)
}

/// Something that can be part of the way to another of its kind.
pub(super) trait Toward: Copy + PartialEq {
    /// The way from here to `to`, `done` of it gone, from 0 to 1.
    fn toward(self, to: Self, done: f32) -> Self;
}

impl Toward for f32 {
    fn toward(self, to: Self, done: f32) -> Self {
        self + (to - self) * done
    }
}

impl Toward for Pos2 {
    fn toward(self, to: Self, done: f32) -> Self {
        self + (to - self) * done
    }
}

/// A thing on its way to its place, from where it was, since when.
#[derive(Clone, Copy)]
pub(super) struct Glide<T> {
    from: T,
    to: T,
    since: f64,
}

/// Where the things `ids` are in this frame: each glides to its place in
/// `places` over `time` seconds, or goes at once when `time` is 0. The
/// glides are kept under `key`, and the window draws again while one is on
/// its way.
pub(super) fn glide<T>(
    ctx: &egui::Context,
    key: egui::Id,
    ids: &[u64],
    places: &[T],
    time: f32,
) -> Vec<T>
where
    T: Toward + Send + Sync + 'static,
{
    let now = ctx.input(|i| i.time);
    let on_the_way = ctx.data_mut(|data| {
        let glides = data.get_temp_mut_or_default::<HashMap<u64, Glide<T>>>(key);
        glide_at(glides, ids, places, now, time)
    });
    if on_the_way != places {
        ctx.request_repaint();
    }
    on_the_way
}

/// `glide` at the time `now`, with the glides in `glides`. A thing not
/// asked for is forgotten, so when it shows again it starts at its place
/// and not where it last was. A new thing starts at its place too.
pub(super) fn glide_at<T: Toward>(
    glides: &mut HashMap<u64, Glide<T>>,
    ids: &[u64],
    places: &[T],
    now: f64,
    time: f32,
) -> Vec<T> {
    let at = |glide: &Glide<T>| {
        let gone = if time > 0.0 {
            ((now - glide.since) as f32 / time).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Exactly its place at the end, so the glide is over.
        if gone >= 1.0 {
            glide.to
        } else {
            glide.from.toward(glide.to, ease_out(gone))
        }
    };
    glides.retain(|id, _| ids.contains(id));
    ids.iter()
        .zip(places)
        .map(|(&id, &to)| {
            let glide = glides.entry(id).or_insert(Glide {
                from: to,
                to,
                since: now,
            });
            if glide.to != to {
                // From wherever it is on its way, to its new place.
                *glide = Glide {
                    from: at(glide),
                    to,
                    since: now,
                };
            }
            at(glide)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The curve starts at 0, ends at 1, never goes back, and has most of
    /// the way behind it after a quarter of the time.
    #[test]
    fn the_curve_is_quick_at_first_and_ends_in_place() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!(ease_out(0.25) > 0.7);
        let steps: Vec<f32> = (0..=20).map(|step| ease_out(step as f32 / 20.0)).collect();
        assert!(steps.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    /// After a delete the row below glides up into the gap over the time
    /// given, and is exactly in its place at the end.
    #[test]
    fn a_row_glides_to_its_new_place_and_stops_there() {
        let mut glides = HashMap::new();
        assert_eq!(glide_at(&mut glides, &[7], &[100.0], 1.0, 0.2), [100.0]);
        let start = glide_at(&mut glides, &[7], &[40.0], 2.0, 0.2);
        assert_eq!(start, [100.0], "it starts where it was");
        let halfway = glide_at(&mut glides, &[7], &[40.0], 2.1, 0.2)[0];
        assert!(halfway > 40.0 && halfway < 50.0, "{halfway}");
        assert_eq!(glide_at(&mut glides, &[7], &[40.0], 2.2, 0.2), [40.0]);
        assert_eq!(glide_at(&mut glides, &[7], &[40.0], 9.0, 0.2), [40.0]);
    }

    /// A row scrolled out of view is forgotten. When it comes back, also
    /// while the others glide, it is at its place at once, not on its way
    /// from where it was long ago.
    #[test]
    fn a_row_that_left_the_screen_does_not_glide_from_its_old_place() {
        let mut glides = HashMap::new();
        glide_at(&mut glides, &[1, 2], &[0.0, 50.0], 1.0, 0.2);
        glide_at(&mut glides, &[1], &[0.0], 2.0, 0.2);
        assert_eq!(glides.len(), 1, "the second is forgotten");
        let back = glide_at(&mut glides, &[1, 2], &[0.0, 500.0], 3.0, 0.2);
        assert_eq!(back, [0.0, 500.0]);
    }

    /// With animations off (no time) a thing is at its new place at once.
    #[test]
    fn without_animations_nothing_glides() {
        let mut glides = HashMap::new();
        glide_at(&mut glides, &[1], &[Pos2::new(0.0, 0.0)], 1.0, 0.0);
        let moved = glide_at(&mut glides, &[1], &[Pos2::new(30.0, 60.0)], 1.0, 0.0);
        assert_eq!(moved, [Pos2::new(30.0, 60.0)]);
    }
}
