//! Where a color scale in classes is cut — `color(poverty, levels = 5)` and
//! `color(poverty, at = c(10, 15, 20, 30))` (ruled 2026-12-23).
//!
//! `at` states the cuts. `levels` states about how many classes there are, and the
//! cuts fall on round numbers: 1, 2 or 5 times a power of ten on a linear scale,
//! 1, 3, 10 or 1, 2, 5, 10 on a log one, and the calendar's own dates on a column of
//! dates. Which class a value then falls in is [`Classes`]'s question.

use crate::ir::ChannelDef;
use crate::render::ticks::{log_cut_sets, time_cut_sets};
use crate::scale::{domain_of, ChannelScale, Classes, Warp};
use crate::time::TimeUnit;

/// The scale a binding asks for, cut into classes when it asks for them.
pub(crate) fn scale(col: &[f64], def: Option<&ChannelDef>, unit: Option<TimeUnit>) -> ChannelScale {
    let sc = ChannelScale::of(col, def);
    let Some(def) = def else { return sc };
    let stated = domain_of(Some(def));
    if let Some(at) = &def.at {
        return sc.in_classes(Classes::new(at.clone(), stated));
    }
    let Some(levels) = def.levels else { return sc };
    // A column of whole numbers is never cut between two of them: classes 0 to 0.5
    // and 0.5 to 1 of a count would hold the zeros and nothing.
    let whole = col.iter().filter(|v| v.is_finite()).all(|v| v.fract() == 0.0);
    let Some((cuts, (lo, hi))) = round_cuts(
        (sc.min(), sc.max()), levels.saturating_sub(1).max(1), sc.warp(), unit, whole,
    ) else {
        // One value has no range to cut, and is keyed as the one value it is.
        return sc;
    };
    // A stated end is the end of the scale, so the legend prints it; an end left to
    // the data is the next round number out, which the first and last class reach to.
    sc.in_classes(Classes::new(cuts, (stated.0.or(Some(lo)), stated.1.or(Some(hi)))))
}

/// About `target` round values strictly inside the range, with the round value at or
/// beyond each of its ends.
///
/// Each candidate is a ladder of round numbers that reaches past both ends. The one
/// with the number of cuts nearest the target is taken, and on a tie the one with
/// more, as a stated `tick_count` chooses (`ticks::pick_counted`), so that asking for
/// more classes never gives fewer. Life expectancies of 37 to 83 at `levels = 5` tie
/// between steps of 20 and of 10: the first cuts them at 40, 60 and 80, and its two
/// end classes hold almost nothing.
fn round_cuts(
    (lo, hi): (f64, f64), target: usize, warp: Option<Warp>, unit: Option<TimeUnit>, whole: bool,
) -> Option<(Vec<f64>, (f64, f64))> {
    if !(lo.is_finite() && hi.is_finite() && hi > lo) { return None }
    let ladders = match (unit, warp) {
        (Some(unit), _) => time_cut_sets(lo, hi, unit),
        // Under one power of ten a log scale has too few round numbers of its own,
        // and an even step is as readable there. The base is not asked: it never
        // changes a color, so it cannot move a class.
        (None, Some(Warp::Log(_))) if lo > 0.0 && hi / lo >= 10.0 => log_cut_sets(lo, hi),
        _ => even_ladders(lo, hi, target, if whole { 1.0 } else { 0.0 }),
    };
    // A rounding short of an end counts as the end, so 0.3 is not a cut of 0.3 to 0.7.
    let eps = 1e-9 * (hi - lo);
    ladders.into_iter()
        .filter_map(|ladder| {
            let cuts: Vec<f64> = ladder.iter().copied()
                .filter(|v| *v > lo + eps && *v < hi - eps).collect();
            let below = ladder.iter().copied().filter(|v| *v <= lo + eps).last()?;
            let above = ladder.iter().copied().find(|v| *v >= hi - eps)?;
            (!cuts.is_empty()).then_some((cuts, (below, above)))
        })
        .min_by_key(|(cuts, _)| (cuts.len().abs_diff(target), std::cmp::Reverse(cuts.len())))
}

/// Ladders of whole multiples of 1, 2 and 5 times a power of ten, from the multiple
/// at or below `lo` to the one at or above `hi`, no step below `least`.
///
/// Each value is a whole multiple of the step's digits, scaled once, so 0.3 is
/// written `0.3` and never `0.30000000000000004`.
fn even_ladders(lo: f64, hi: f64, target: usize, least: f64) -> Vec<Vec<f64>> {
    let e0 = ((hi - lo) / target as f64).log10().floor() as i32;
    let at = |m: f64, e: i32, k: i64| {
        let digits = k as f64 * m;
        if e >= 0 { digits * 10_f64.powi(e) } else { digits / 10_f64.powi(-e) }
    };
    (e0 - 1..=e0 + 2)
        .flat_map(|e| [1.0, 2.0, 5.0].map(|m| (m, e)))
        .filter(|&(m, e)| at(m, e, 1) > 0.0 && at(m, e, 1) >= least)
        .map(|(m, e)| {
            let step = at(m, e, 1);
            let first = (lo / step + 1e-9).floor() as i64;
            let last = (hi / step - 1e-9).ceil() as i64;
            (first..=last).map(|k| at(m, e, k)).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(lo: f64, hi: f64, levels: usize) -> (Vec<f64>, (f64, f64)) {
        round_cuts((lo, hi), levels - 1, None, None, false).unwrap()
    }

    /// The three cases the ruling was drawn from: `n` classes at round numbers, the
    /// ends at the next round number out.
    #[test]
    fn levels_cuts_at_round_numbers() {
        assert_eq!(cut(3.3, 49.6, 5), (vec![10.0, 20.0, 30.0, 40.0], (0.0, 50.0)));
        assert_eq!(cut(42.08, 82.6, 5), (vec![50.0, 60.0, 70.0, 80.0], (40.0, 90.0)));
        assert_eq!(cut(37.37, 82.6, 6), (vec![40.0, 50.0, 60.0, 70.0, 80.0], (30.0, 90.0)));
        assert_eq!(cut(0.3, 0.7, 4), (vec![0.4, 0.5, 0.6], (0.3, 0.7)));
        assert_eq!(cut(-3.2, 10.4, 4), (vec![0.0, 5.0, 10.0], (-5.0, 15.0)));
    }

    /// The count is a target, and a round step can land beside it; on a tie the
    /// finer step wins, so asking for more classes never gives fewer.
    #[test]
    fn the_count_is_about_and_never_none() {
        for (lo, hi) in [(3.3, 49.6), (0.0, 1.0), (-7.0, 2.0), (1952.0, 2007.0), (1e-6, 3e-6)] {
            let mut before = 0;
            for levels in 2..=20 {
                let n = cut(lo, hi, levels).0.len() + 1;
                assert!(n >= before, "{lo}..{hi}: {levels} gave {n}, and one fewer gave {before}");
                before = n;
                assert!(n >= 2 && n.abs_diff(levels) <= levels / 2 + 1, "{lo}..{hi} at {levels} gave {n}");
            }
        }
    }

    #[test]
    fn a_tie_takes_the_finer_step() {
        assert_eq!(cut(37.37, 82.6, 5), (vec![40.0, 50.0, 60.0, 70.0, 80.0], (30.0, 90.0)));
    }

    #[test]
    fn whole_numbers_are_never_cut_between_two() {
        let (cuts, ends) = round_cuts((0.0, 3.0), 5, None, None, true).unwrap();
        assert_eq!((cuts, ends), (vec![1.0, 2.0], (0.0, 3.0)));
        // Two neighbors have no whole number between them, so there is no cut.
        assert!(round_cuts((0.0, 1.0), 3, None, None, true).is_none());
    }

    /// A log scale is cut at 1, 3, 10 or 1, 2, 5, 10, and at even steps under one
    /// power of ten. The base moves nothing.
    #[test]
    fn a_log_scale_is_cut_at_its_own_round_numbers() {
        let at = |lo: f64, hi: f64, levels: usize, base: f64|
            round_cuts((lo, hi), levels - 1, Some(Warp::Log(base)), None, false).unwrap();
        let (cuts, ends) = at(277.55, 49357.19, 5, 10.0);
        assert_eq!((cuts, ends), (vec![300.0, 1000.0, 3000.0, 10_000.0, 30_000.0], (100.0, 100_000.0)));
        assert_eq!(at(277.55, 49357.19, 5, 2.0), at(277.55, 49357.19, 5, 10.0));
        assert_eq!(at(1.0, 1e8, 5, 10.0).0, vec![100.0, 1e4, 1e6]);
        assert_eq!(at(200.0, 900.0, 4, 10.0).0, vec![400.0, 600.0, 800.0]);
    }

    /// Dates are cut where the calendar turns.
    #[test]
    fn dates_are_cut_at_the_calendar() {
        let day = |y, m, d| crate::time::days_from_civil(y, m, d) as f64 * crate::time::SECS_PER_DAY;
        let (cuts, ends) = round_cuts(
            (day(2001, 3, 9), day(2004, 8, 1)), 3, None, Some(TimeUnit::Day), true).unwrap();
        assert_eq!(cuts, vec![day(2002, 1, 1), day(2003, 1, 1), day(2004, 1, 1)]);
        assert_eq!(ends, (day(2001, 1, 1), day(2005, 1, 1)));
    }

    /// A value on a cut is in the class above it, and the classes run from the
    /// ramp's first color to its last in even steps, whatever their widths.
    #[test]
    fn a_value_on_a_cut_belongs_to_the_class_above() {
        let def = ChannelDef::field("v").with_cuts(&[30.0, 10.0, 15.0]);
        let sc = scale(&[3.3, 49.6], Some(&def), None);
        let f = |v: f64| sc.fraction(v);
        assert_eq!((f(3.3), f(9.99), f(10.0)), (0.0, 0.0, 1.0 / 3.0));
        assert_eq!((f(15.0), f(29.9), f(30.0), f(49.6)), (2.0 / 3.0, 2.0 / 3.0, 1.0, 1.0));
        // A mean of 15 can be computed a rounding short of it.
        assert_eq!(f(15.0 - 2e-15), 2.0 / 3.0);
        assert!(f(f64::NAN).is_nan());
        assert_eq!(sc.classes().unwrap().bounds(), vec![None, Some(10.0), Some(15.0), Some(30.0), None]);
        let back = scale(&[3.3, 49.6], Some(&def.with_reverse()), None);
        assert_eq!((back.fraction(3.3), back.fraction(49.6)), (1.0, 0.0));
    }

    /// The stretch between two values takes a class the legend has: the class of the
    /// value halfway, on the scale the values are read by.
    #[test]
    fn a_stretch_between_two_classes_takes_one_of_the_classes() {
        let def = ChannelDef::field("v").with_cuts(&[10.0, 20.0, 30.0]);
        let sc = scale(&[0.0, 40.0], Some(&def), None);
        assert_eq!(sc.between(5.0, 25.0), sc.fraction(15.0));
        assert_eq!(sc.between(2.0, 2.0), 0.0);
        assert!(sc.between(f64::NAN, 2.0).is_nan());
        let log = scale(&[1.0, 100.0], Some(&ChannelDef::field("v").with_scale(crate::ir::ScaleType::Log)
            .with_cuts(&[9.0, 20.0])), None);
        assert_eq!(log.between(1.0, 100.0), log.fraction(10.0));
        // A smooth scale is the mean of the two places it always was.
        let smooth = scale(&[0.0, 40.0], Some(&ChannelDef::field("v")), None);
        assert_eq!(smooth.between(0.0, 40.0), 0.5);
    }
}
