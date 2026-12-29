//! From frames to answers: how smooth was it, which hitches were there, and where do they come from?

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::frames::Frame;

/// What Windows said about the PC in one second of the recording.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    /// Milliseconds of the performance counter.
    pub at: f64,
    pub game_in_front: bool,
    pub chip_memory_used_mb: u64,
    pub memory_free_mb: u64,
    /// Pages Windows had to fetch from the drive, per second.
    pub pages_read: f64,
    /// Processor time of the busiest other program, in cores.
    pub other_cores: f32,
    pub other_program: String,
    /// Growth of the driver's shader cache.
    pub cache_grown_kb: u64,
}

/// A shader being built, in milliseconds of the performance counter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Compile {
    pub from: f64,
    pub to: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Cause.ts")]
pub enum Cause {
    /// The driver had to build a shader first.
    Shaders,
    /// The memory of the graphics card was full.
    ChipMemory,
    /// Data had to come back from the drive because main memory was short.
    MainMemory,
    /// The picture was simply too much for the graphics card.
    Chip,
    /// Another program took the processor.
    OtherProgram,
    /// The game itself: a new area, a big fight, its own housekeeping.
    Game,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Hitch.ts")]
pub struct Hitch {
    /// Seconds since the start of the recording.
    pub at: f32,
    /// How long the picture stood still, in milliseconds.
    pub ms: f32,
    pub cause: Cause,
    /// Measured directly; otherwise the most likely explanation.
    pub sure: bool,
    pub program: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Stats.ts")]
pub struct Stats {
    /// Seconds that count: without loading screens and without time in other windows.
    pub seconds: f32,
    pub fps: f32,
    /// 99 percent of all frames are faster than this.
    pub low: f32,
    pub hitches_per_minute: f32,
    /// Blocks of ten seconds, for telling a difference from noise.
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "Block.ts")]
pub struct Block {
    pub fps: f32,
    pub low: f32,
}

/// One point of the curve: many frames together.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "CurvePoint.ts")]
pub struct CurvePoint {
    /// Seconds since the start.
    pub at: f32,
    /// Usual frame time in milliseconds.
    pub usual: f32,
    pub worst: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Analysis.ts")]
pub struct Analysis {
    pub stats: Stats,
    pub hitches: Vec<Hitch>,
    pub curve: Vec<CurvePoint>,
    /// Shader builds were recorded, so "shaders" is a fact and not a guess.
    pub shaders_known: bool,
    /// A frame limit this PC would have held nearly all the time.
    pub limit: Option<u32>,
}

/// Longer pauses are loading screens.
const PAUSE: f32 = 2000.0;
const CURVE: usize = 900;
/// Frames on both sides that say what is usual at this moment.
const AROUND: usize = 30;

pub fn analyse(
    frames: &[Frame],
    samples: &[Sample],
    compiles: Option<&[Compile]>,
    chip_memory_mb: u64,
    hertz: Option<u32>,
) -> Analysis {
    let Some(start) = frames.first().map(|f| f.at) else { return Analysis::default() };
    let in_front = |at: f64| near(samples, at).is_none_or(|s| s.game_in_front);
    let frames: Vec<Frame> = frames.iter().filter(|f| f.time < PAUSE && in_front(f.at)).copied().collect();
    let usual = usual(&frames);
    let compiles = compiles.map(joined);
    let mut hitches = Vec::new();
    for (frame, usual) in frames.iter().zip(&usual) {
        let extra = frame.time - usual;
        if frame.time <= usual * 2.5 || extra < 12.0 {
            continue;
        }
        let around = Around { samples, compiles: compiles.as_deref(), chip_memory_mb };
        let (cause, sure, program) = around.cause(frame, extra);
        hitches.push(Hitch {
            at: ((frame.at - start) / 1000.0) as f32,
            ms: frame.time,
            cause,
            sure,
            program,
        });
    }
    Analysis {
        limit: limit(&frames, hertz),
        stats: stats(&frames, hitches.len()),
        curve: curve(&frames, &usual, start),
        shaders_known: compiles.is_some(),
        hitches,
    }
}

struct Around<'a> {
    samples: &'a [Sample],
    compiles: Option<&'a [Compile]>,
    chip_memory_mb: u64,
}

impl Around<'_> {
    fn cause(&self, frame: &Frame, extra: f32) -> (Cause, bool, Option<String>) {
        let from = frame.at - f64::from(frame.time);
        let busy_chip = frame.gpu >= 0.7 * frame.time;
        if let Some(compiles) = self.compiles {
            let first = compiles.partition_point(|c| c.to < from);
            let built: f64 = compiles[first..]
                .iter()
                .take_while(|c| c.from < frame.at)
                .map(|c| c.to.min(frame.at) - c.from.max(from))
                .sum();
            if built >= 0.3 * f64::from(extra) {
                return (Cause::Shaders, true, None);
            }
        }
        let Some(sample) = near(self.samples, frame.at) else {
            return if busy_chip { (Cause::Chip, true, None) } else { (Cause::Game, false, None) };
        };
        let grown = |s: &Sample| (s.at - frame.at).abs() < 1500.0 && s.cache_grown_kb > 0;
        if self.compiles.is_none() && !busy_chip && self.samples.iter().any(grown) {
            return (Cause::Shaders, false, None);
        }
        let full = self.chip_memory_mb > 0 && sample.chip_memory_used_mb * 100 >= self.chip_memory_mb * 96;
        if full {
            return (Cause::ChipMemory, false, None);
        }
        if busy_chip {
            return (Cause::Chip, true, None);
        }
        if sample.memory_free_mb < 1024 || sample.pages_read >= 1500.0 {
            return (Cause::MainMemory, false, None);
        }
        if sample.other_cores >= 2.0 {
            return (Cause::OtherProgram, false, Some(sample.other_program.clone()));
        }
        (Cause::Game, false, None)
    }
}

/// The sample that covers this moment.
fn near(samples: &[Sample], at: f64) -> Option<&Sample> {
    let next = samples.partition_point(|s| s.at < at);
    let nearest = [next.checked_sub(1), Some(next)].into_iter().flatten().filter_map(|i| samples.get(i));
    nearest
        .filter(|s| (s.at - at).abs() < 3000.0)
        .min_by(|a, b| (a.at - at).abs().total_cmp(&(b.at - at).abs()))
}

/// Overlapping builds on several threads become one stretch of time.
fn joined(compiles: &[Compile]) -> Vec<Compile> {
    let mut sorted = compiles.to_vec();
    sorted.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut joined: Vec<Compile> = Vec::new();
    for next in sorted {
        match joined.last_mut() {
            Some(last) if next.from <= last.to => last.to = last.to.max(next.to),
            _ => joined.push(next),
        }
    }
    joined
}

/// Median of the frames around each frame.
fn usual(frames: &[Frame]) -> Vec<f32> {
    let mut window: Vec<f32> = Vec::with_capacity(2 * AROUND + 1);
    let insert = |window: &mut Vec<f32>, time: f32| {
        let at = window.partition_point(|t| *t < time);
        window.insert(at, time);
    };
    for frame in frames.iter().take(AROUND) {
        insert(&mut window, frame.time);
    }
    (0..frames.len())
        .map(|i| {
            if let Some(next) = frames.get(i + AROUND) {
                insert(&mut window, next.time);
            }
            if let Some(gone) = i.checked_sub(AROUND + 1) {
                let at = window.partition_point(|t| *t < frames[gone].time);
                window.remove(at);
            }
            window[window.len() / 2]
        })
        .collect()
}

fn fps(ms: f32) -> f32 {
    if ms > 0.0 { 1000.0 / ms } else { 0.0 }
}

/// Average rate and the rate 99 percent of the frames reach.
fn block(frames: &[Frame]) -> Block {
    let mut times: Vec<f32> = frames.iter().map(|f| f.time).collect();
    times.sort_by(f32::total_cmp);
    let average = times.iter().sum::<f32>() / times.len().max(1) as f32;
    let slow = times.get((times.len() * 99 / 100).min(times.len().saturating_sub(1))).copied().unwrap_or(0.0);
    Block { fps: fps(average), low: fps(slow) }
}

fn stats(frames: &[Frame], hitches: usize) -> Stats {
    let seconds = frames.iter().map(|f| f64::from(f.time)).sum::<f64>() / 1000.0;
    let all = block(frames);
    let mut blocks = Vec::new();
    let (mut first, mut length) = (0, 0.0);
    for (i, frame) in frames.iter().enumerate() {
        length += frame.time;
        if length >= 10_000.0 {
            blocks.push(block(&frames[first..=i]));
            (first, length) = (i + 1, 0.0);
        }
    }
    let per_minute = if seconds > 1.0 { hitches as f64 * 60.0 / seconds } else { 0.0 };
    Stats {
        seconds: seconds as f32,
        fps: all.fps,
        low: all.low,
        hitches_per_minute: per_minute as f32,
        blocks,
    }
}

fn curve(frames: &[Frame], usual: &[f32], start: f64) -> Vec<CurvePoint> {
    let size = frames.len().div_ceil(CURVE).max(1);
    frames
        .chunks(size)
        .zip(usual.chunks(size))
        .map(|(frames, usual)| CurvePoint {
            at: ((frames[0].at - start) / 1000.0) as f32,
            usual: usual[usual.len() / 2],
            worst: frames.iter().map(|f| f.time).fold(0.0, f32::max),
        })
        .collect()
}

/// The rate that was held in 98 of 100 seconds, rounded down to a multiple of five. Only if it calms something down:
/// clearly below the average and below the rate of the screen.
fn limit(frames: &[Frame], hertz: Option<u32>) -> Option<u32> {
    // The median of each second: a single hitch is not a reason for a limit, a slow second is
    let mut seconds = Vec::new();
    let (mut second, mut length) = (Vec::new(), 0.0f32);
    for frame in frames {
        second.push(frame.time);
        length += frame.time;
        if length >= 1000.0 {
            second.sort_by(f32::total_cmp);
            seconds.push(fps(second[second.len() / 2]));
            second.clear();
            length = 0.0;
        }
    }
    if seconds.len() < 20 {
        return None;
    }
    let average = seconds.iter().sum::<f32>() / seconds.len() as f32;
    seconds.sort_by(f32::total_cmp);
    let held = seconds[seconds.len() / 50];
    let limit = (held / 5.0).floor() as u32 * 5;
    let helps = limit >= 30 && held < average * 0.93 && hertz.is_none_or(|hertz| limit < hertz);
    helps.then_some(limit)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Outlook.ts")]
pub enum Outlook {
    Better,
    /// The difference is no larger than what happens anyway from run to run.
    Same,
    Worse,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Change.ts")]
pub struct Change {
    pub before: f32,
    pub after: f32,
    pub outlook: Outlook,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "Comparison.ts")]
pub struct Comparison {
    pub fps: Change,
    pub low: Change,
    pub hitches: Change,
}

/// `None` when one side has nothing to compare.
pub fn compare(before: &[&Stats], after: &[&Stats]) -> Option<Comparison> {
    let values = |runs: &[&Stats], of: fn(&Stats) -> f32| runs.iter().map(|s| of(s)).collect::<Vec<_>>();
    let blocks = |runs: &[&Stats], of: fn(&Block) -> f32| -> Vec<f32> {
        runs.iter().flat_map(|s| &s.blocks).map(of).collect()
    };
    let change = |of_run: fn(&Stats) -> f32, of_block: Option<fn(&Block) -> f32>, least: f32, more: bool| {
        let (a, b) = (values(before, of_run), values(after, of_run));
        let (from, to) = (mean(&a)?, mean(&b)?);
        // Whatever is larger: the spread between the runs, or the one inside of them
        let mut noise = spread(&a).max(spread(&b)).max(least);
        if let Some(of) = of_block {
            for inside in [blocks(before, of), blocks(after, of)] {
                noise = noise.max(1.5 * spread(&inside) / (inside.len().max(1) as f32).sqrt());
            }
        }
        let outlook = match to - from {
            d if d.abs() <= 2.0 * noise => Outlook::Same,
            d if (d > 0.0) == more => Outlook::Better,
            _ => Outlook::Worse,
        };
        Some(Change { before: from, after: to, outlook })
    };
    let one_percent = |of: fn(&Stats) -> f32| mean(&values(before, of)).map(|m| m * 0.01);
    Some(Comparison {
        fps: change(|s| s.fps, Some(|b| b.fps), one_percent(|s| s.fps)?, true)?,
        low: change(|s| s.low, Some(|b| b.low), one_percent(|s| s.low)?, true)?,
        hitches: change(|s| s.hitches_per_minute, None, 1.0, false)?,
    })
}

fn mean(values: &[f32]) -> Option<f32> {
    (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
}

/// Standard deviation, 0 for a single value.
fn spread(values: &[f32]) -> f32 {
    let Some(mean) = mean(values).filter(|_| values.len() > 1) else { return 0.0 };
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / (values.len() - 1) as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames of these lengths, one after the other, each with half its time on the processor.
    fn frames(times: impl IntoIterator<Item = f32>) -> Vec<Frame> {
        let mut at = 10_000.0;
        times
            .into_iter()
            .map(|time| {
                at += f64::from(time);
                Frame { at, time, cpu: time * 0.5, gpu: time * 0.4 }
            })
            .collect()
    }

    fn calm(seconds: usize) -> impl Iterator<Item = f32> {
        // 60 fps with the usual small unrest
        (0..seconds * 60).map(|i| 16.67 + (i % 7) as f32 * 0.1 - 0.3)
    }

    fn sample(at: f64) -> Sample {
        Sample {
            at,
            game_in_front: true,
            memory_free_mb: 8000,
            chip_memory_used_mb: 5000,
            ..Sample::default()
        }
    }

    fn with_hitch(change: impl Fn(&mut Frame, &mut Sample)) -> Hitch {
        let mut all = frames(calm(5).chain([120.0]).chain(calm(5)));
        let hitch = all.iter_mut().find(|f| f.time == 120.0).unwrap();
        let mut now = sample(hitch.at);
        change(hitch, &mut now);
        let mut analysis = analyse(&all, &[now], None, 8000, None);
        assert_eq!(analysis.hitches.len(), 1);
        analysis.hitches.remove(0)
    }

    #[test]
    fn calm_play_has_no_hitches() {
        let analysis = analyse(&frames(calm(60)), &[], None, 0, Some(144));
        assert_eq!(analysis.hitches, []);
        assert!((analysis.stats.fps - 60.0).abs() < 0.5 && (analysis.stats.low - 59.0).abs() < 1.5);
        assert!(
            (analysis.stats.seconds - 60.0).abs() < 0.5 && (5..=6).contains(&analysis.stats.blocks.len())
        );
        assert_eq!(analysis.limit, None, "nothing to calm down");
        assert!(analysis.curve.len() <= CURVE && !analysis.curve.is_empty());
    }

    #[test]
    fn names_the_likely_cause() {
        let cause = |change: &dyn Fn(&mut Frame, &mut Sample)| {
            let hitch = with_hitch(change);
            (hitch.cause, hitch.sure)
        };
        assert_eq!(cause(&|_, _| ()), (Cause::Game, false));
        assert_eq!(cause(&|f, _| f.gpu = 110.0), (Cause::Chip, true));
        assert_eq!(cause(&|_, s| s.cache_grown_kb = 300), (Cause::Shaders, false));
        assert_eq!(cause(&|_, s| s.chip_memory_used_mb = 7900), (Cause::ChipMemory, false));
        assert_eq!(cause(&|_, s| s.pages_read = 9000.0), (Cause::MainMemory, false));
        assert_eq!(cause(&|_, s| s.memory_free_mb = 300), (Cause::MainMemory, false));
        let other = with_hitch(|_, s| {
            s.other_cores = 3.0;
            s.other_program = "backup.exe".into();
        });
        assert_eq!((other.cause, other.program.as_deref()), (Cause::OtherProgram, Some("backup.exe")));
        assert!((other.at - 5.0).abs() < 0.3 && other.ms == 120.0);
    }

    #[test]
    fn recorded_shader_builds_are_facts() {
        let all = frames(calm(5).chain([120.0]).chain(calm(5)).chain([90.0]).chain(calm(1)));
        let at = |ms: f32| all.iter().find(|f| f.time == ms).unwrap().at;
        // Two threads build at once: 40 ms together, not 70
        let compiles = [
            Compile { from: at(120.0) - 60.0, to: at(120.0) - 20.0 },
            Compile { from: at(120.0) - 50.0, to: at(120.0) - 20.0 },
            Compile { from: at(90.0) - 500.0, to: at(90.0) - 200.0 },
        ];
        let grown = Sample { cache_grown_kb: 100, ..sample(at(90.0)) };
        let analysis = analyse(&all, &[grown], Some(&compiles), 0, None);
        let causes: Vec<_> = analysis.hitches.iter().map(|h| (h.cause, h.sure)).collect();
        assert_eq!(causes, [(Cause::Shaders, true), (Cause::Game, false)], "a guess never beats the record");
        assert!(analysis.shaders_known);
    }

    #[test]
    fn loading_and_other_windows_do_not_count() {
        let all = frames(calm(5).chain([9000.0]).chain(calm(5)));
        let analysis = analyse(&all, &[], None, 0, None);
        assert_eq!(analysis.hitches, []);
        assert!((analysis.stats.seconds - 10.0).abs() < 0.3);
        let away = Sample { game_in_front: false, ..sample(all[0].at) };
        assert!(analyse(&all, &[away], None, 0, None).stats.seconds < 8.0);
        assert_eq!(analyse(&[], &[], None, 0, None), Analysis::default());
    }

    #[test]
    fn proposes_a_limit_the_pc_can_hold() {
        // 90 fps, in one second of eight only 63
        let times = (0..80).flat_map(|s| {
            let fps = if s % 8 == 0 { 63 } else { 90 };
            (0..fps).map(move |_| 1000.0 / fps as f32)
        });
        let all = frames(times);
        assert_eq!(analyse(&all, &[], None, 0, Some(144)).limit, Some(60));
        assert_eq!(analyse(&all, &[], None, 0, Some(60)).limit, None, "the screen limits already");
    }

    #[test]
    fn a_difference_has_to_be_larger_than_the_noise() {
        let run = |fps: f32, hitches: f32| {
            let blocks =
                (0..6).map(|i| Block { fps: fps + (i % 3) as f32 - 1.0, low: fps * 0.7 + (i % 2) as f32 });
            Stats {
                seconds: 60.0,
                fps,
                low: fps * 0.7,
                hitches_per_minute: hitches,
                blocks: blocks.collect(),
            }
        };
        let verdict = |a: &[Stats], b: &[Stats]| {
            let c = compare(&a.iter().collect::<Vec<_>>(), &b.iter().collect::<Vec<_>>()).unwrap();
            (c.fps.outlook, c.low.outlook, c.hitches.outlook)
        };
        use Outlook::{Better, Same, Worse};
        assert_eq!(verdict(&[run(60.0, 5.0)], &[run(60.8, 5.5)]), (Same, Same, Same));
        assert_eq!(verdict(&[run(60.0, 9.0)], &[run(75.0, 2.0)]), (Better, Better, Better));
        assert_eq!(verdict(&[run(75.0, 2.0)], &[run(60.0, 9.0)]), (Worse, Worse, Worse));
        // The runs themselves differ more than before and after
        let wild = [run(50.0, 2.0), run(70.0, 12.0)];
        assert_eq!(verdict(&wild, &[run(65.0, 6.0), run(66.0, 7.0)]), (Same, Same, Same));
        assert!(compare(&[], &[&run(60.0, 1.0)]).is_none());
    }
}
