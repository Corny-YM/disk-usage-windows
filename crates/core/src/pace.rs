//! How far a long piece of work is, and how long it will still take.

use std::collections::VecDeque;
use std::time::Duration;

/// Speed is judged by this much of the recent past, and by the whole.
const RECENT: Duration = Duration::from_secs(30);
const SAMPLE: Duration = Duration::from_millis(250);
/// Before this any guess would be wild.
const TOO_EARLY: Duration = Duration::from_secs(3);
/// Without a step for this long the old guess is no longer true.
const STUCK: Duration = Duration::from_secs(10);

/// Fed with the part that is done, tells the time that is left. Never goes
/// back, and rather says nothing than something it cannot know.
#[derive(Clone, Debug, Default)]
pub struct Pace {
    part: f64,
    first: Option<(Duration, f64)>,
    samples: VecDeque<(Duration, f64)>,
    now: Duration,
    /// When `part` last grew.
    grew: Duration,
    left: Option<f64>,
}

impl Pace {
    /// `elapsed` since the work began, `part` from 0 to 1.
    pub fn update(&mut self, elapsed: Duration, part: f64) {
        let part = if part.is_finite() { part } else { 0. };
        let part = part.clamp(self.part, 1.);
        self.now = elapsed;
        if part > self.part || self.first.is_none() {
            self.grew = elapsed;
        }
        self.part = part;
        let (began, at_first) = *self.first.get_or_insert((elapsed, part));
        if let Some((last, _)) = self.samples.back()
            && elapsed.saturating_sub(*last) < SAMPLE
        {
            return;
        }
        let since = self
            .samples
            .back()
            .map_or(Duration::ZERO, |(last, _)| elapsed.saturating_sub(*last));
        self.samples.push_back((elapsed, part));
        // The oldest one kept lies just outside, so the span stays full.
        while self
            .samples
            .get(1)
            .is_some_and(|(at, _)| elapsed.saturating_sub(*at) >= RECENT)
        {
            self.samples.pop_front();
        }
        let ran = elapsed.saturating_sub(began);
        if ran < TOO_EARLY || part - at_first < 0.005 {
            return;
        }
        let speed = |(at, had): (Duration, f64)| {
            (part - had) / elapsed.saturating_sub(at).as_secs_f64().max(0.001)
        };
        let recent = self.samples.front().map_or(0., |first| speed(*first));
        // The recent past says more, the whole keeps it steady.
        let speed = recent * 0.8 + speed((began, at_first)) * 0.2;
        let guess = (1. - part) / speed;
        // A new guess counts a little at a time, so the number does not jump.
        self.left = Some(self.left.map_or(guess, |left| {
            let expected = (left - since.as_secs_f64()).max(0.);
            expected + (guess - expected) * 0.1
        }));
    }

    /// From 0 to 1.
    pub fn part(&self) -> f64 {
        self.part
    }

    /// 0 to 99: whoever does the work says when it is over.
    pub fn percent(&self) -> u8 {
        (self.part * 100.).min(99.) as u8
    }

    /// `None` while there is nothing to go by.
    pub fn left(&self) -> Option<Duration> {
        if self.now.saturating_sub(self.grew) >= STUCK {
            return None;
        }
        self.left.and_then(|s| Duration::try_from_secs_f64(s).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten updates a second.
    fn run(pace: &mut Pace, seconds: std::ops::Range<u64>, part: impl Fn(f64) -> f64) {
        for tenth in seconds.start * 10..seconds.end * 10 {
            let at = Duration::from_millis(tenth * 100);
            pace.update(at, part(at.as_secs_f64()));
        }
    }

    fn left(pace: &Pace) -> f64 {
        pace.left().unwrap().as_secs_f64()
    }

    #[test]
    fn steady_work_ends_when_it_says() {
        let mut pace = Pace::default();
        run(&mut pace, 0..2, |t| t / 100.);
        assert_eq!(pace.left(), None);
        run(&mut pace, 2..40, |t| t / 100.);
        assert!((left(&pace) - 60.).abs() < 2., "{}", left(&pace));
        assert_eq!(pace.percent(), 39);
    }

    #[test]
    fn follows_a_change_of_speed() {
        let mut pace = Pace::default();
        // Half in 20 seconds, then five times slower.
        run(&mut pace, 0..20, |t| t / 40.);
        run(&mut pace, 20..60, |t| 0.5 + (t - 20.) / 200.);
        let really = 60.;
        assert!((left(&pace) - really).abs() < 25., "{}", left(&pace));
    }

    #[test]
    fn says_nothing_when_stuck() {
        let mut pace = Pace::default();
        run(&mut pace, 0..10, |t| t / 100.);
        assert!(pace.left().is_some());
        run(&mut pace, 10..25, |_| 0.1);
        assert_eq!(pace.left(), None);
        run(&mut pace, 25..30, |t| 0.1 + (t - 25.) / 100.);
        assert!(pace.left().is_some());
    }

    #[test]
    fn never_goes_back_or_past_the_end() {
        let mut pace = Pace::default();
        pace.update(Duration::from_secs(1), 0.6);
        pace.update(Duration::from_secs(2), 0.4);
        assert_eq!(pace.part(), 0.6);
        pace.update(Duration::from_secs(3), f64::NAN);
        pace.update(Duration::from_secs(4), 7.);
        assert_eq!((pace.part(), pace.percent()), (1., 99));
    }
}
