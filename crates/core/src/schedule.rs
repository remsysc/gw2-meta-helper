use crate::model::{EventSchedule, RepeatMode};

pub const SECONDS_PER_MINUTE: i64 = 60;
pub const SECONDS_PER_DAY: i64 = 86_400;
pub const SECONDS_PER_WEEK: i64 = 604_800;
pub const WEEKLY_RESET_OFFSET_SECONDS: i64 = 372_600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventTiming {
    pub active_start_utc: Option<i64>,
    pub next_start_utc: i64,
    pub seconds_until_next: i64,
    pub seconds_remaining_active: Option<i64>,
}

pub fn daily_reset_start_utc(now_utc: i64) -> i64 {
    now_utc.div_euclid(SECONDS_PER_DAY) * SECONDS_PER_DAY
}

pub fn next_daily_reset_utc(now_utc: i64) -> i64 {
    daily_reset_start_utc(now_utc) + SECONDS_PER_DAY
}

pub fn weekly_reset_start_utc(now_utc: i64) -> i64 {
    (now_utc - WEEKLY_RESET_OFFSET_SECONDS).div_euclid(SECONDS_PER_WEEK) * SECONDS_PER_WEEK
        + WEEKLY_RESET_OFFSET_SECONDS
}

pub fn next_weekly_reset_utc(now_utc: i64) -> i64 {
    weekly_reset_start_utc(now_utc) + SECONDS_PER_WEEK
}

pub fn is_completed_for_current_window(
    repeat_mode: RepeatMode,
    completed_at_utc: Option<i64>,
    now_utc: i64,
) -> bool {
    let Some(completed_at) = completed_at_utc else {
        return false;
    };

    match repeat_mode {
        RepeatMode::Always => false,
        RepeatMode::Daily => completed_at >= daily_reset_start_utc(now_utc),
        RepeatMode::Weekly => completed_at >= weekly_reset_start_utc(now_utc),
    }
}

pub fn event_timing(schedule: &EventSchedule, duration_minutes: u16, now_utc: i64) -> EventTiming {
    let duration_secs = (duration_minutes as i64) * SECONDS_PER_MINUTE;
    let day_start = daily_reset_start_utc(now_utc);

    let mut candidate_starts = Vec::new();
    match schedule {
        EventSchedule::Cycle {
            offset_minutes,
            interval_minutes,
        } => {
            let interval = (*interval_minutes).max(1) as i64;
            let offset = (*offset_minutes as i64) % interval;
            for day_offset in [-1_i64, 0, 1] {
                let base_day = day_start + day_offset * SECONDS_PER_DAY;
                let mut minute = offset;
                while minute < 1_440 {
                    candidate_starts.push(base_day + minute * SECONDS_PER_MINUTE);
                    minute += interval;
                }
            }
        }
        EventSchedule::FixedUtcMinutes { minutes_of_day } => {
            for day_offset in [-1_i64, 0, 1] {
                let base_day = day_start + day_offset * SECONDS_PER_DAY;
                for &minute in minutes_of_day {
                    if minute < 1_440 {
                        candidate_starts.push(base_day + (minute as i64) * SECONDS_PER_MINUTE);
                    }
                }
            }
        }
    }

    candidate_starts.sort_unstable();
    candidate_starts.dedup();

    if candidate_starts.is_empty() {
        return EventTiming {
            active_start_utc: None,
            next_start_utc: now_utc + SECONDS_PER_DAY,
            seconds_until_next: SECONDS_PER_DAY,
            seconds_remaining_active: None,
        };
    }

    let mut active_start_utc = None;
    let mut seconds_remaining_active = None;
    let mut next_start_utc = None;

    for &start in &candidate_starts {
        if start <= now_utc && now_utc < start + duration_secs {
            active_start_utc = Some(start);
            seconds_remaining_active = Some((start + duration_secs) - now_utc);
        }
        if start > now_utc && next_start_utc.is_none() {
            next_start_utc = Some(start);
        }
    }

    let resolved_next = next_start_utc.unwrap_or_else(|| candidate_starts[0] + SECONDS_PER_DAY);
    EventTiming {
        active_start_utc,
        next_start_utc: resolved_next,
        seconds_until_next: resolved_next - now_utc,
        seconds_remaining_active,
    }
}

pub fn occurrences_in_window(
    schedule: &EventSchedule,
    duration_minutes: u16,
    window_start_utc: i64,
    window_end_utc: i64,
) -> Vec<(i64, i64)> {
    if window_end_utc <= window_start_utc || duration_minutes == 0 {
        return Vec::new();
    }

    let duration_secs = (duration_minutes as i64) * SECONDS_PER_MINUTE;
    let first_day = daily_reset_start_utc(window_start_utc - duration_secs) - SECONDS_PER_DAY;
    let last_day = daily_reset_start_utc(window_end_utc) + SECONDS_PER_DAY;

    let mut starts = Vec::new();
    let mut day = first_day;
    while day <= last_day {
        match schedule {
            EventSchedule::Cycle {
                offset_minutes,
                interval_minutes,
            } => {
                let interval = (*interval_minutes).max(1) as i64;
                let offset = (*offset_minutes as i64) % interval;
                let mut minute = offset;
                while minute < 1_440 {
                    starts.push(day + minute * SECONDS_PER_MINUTE);
                    minute += interval;
                }
            }
            EventSchedule::FixedUtcMinutes { minutes_of_day } => {
                for &minute in minutes_of_day {
                    if minute < 1_440 {
                        starts.push(day + (minute as i64) * SECONDS_PER_MINUTE);
                    }
                }
            }
        }
        day += SECONDS_PER_DAY;
    }

    starts.sort_unstable();
    starts.dedup();

    starts
        .into_iter()
        .map(|start| (start, start + duration_secs))
        .filter(|&(start, end)| end > window_start_utc && start < window_end_utc)
        .collect()
}

pub fn format_countdown(seconds: i64) -> String {
    let clamped = seconds.max(0);
    let hours = clamped / 3_600;
    let minutes = (clamped % 3_600) / 60;
    let secs = clamped % 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

pub fn format_utc_hm(timestamp_utc: i64) -> String {
    let seconds_in_day = timestamp_utc.rem_euclid(SECONDS_PER_DAY);
    let hours = seconds_in_day / 3_600;
    let minutes = (seconds_in_day % 3_600) / 60;
    format!("{hours:02}:{minutes:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_reset_boundary_exact() {
        let before = 1_700_006_399;
        let at_reset = 1_700_006_400;
        assert_eq!(at_reset % SECONDS_PER_DAY, 0);
        assert_eq!(daily_reset_start_utc(before), at_reset - SECONDS_PER_DAY);
        assert_eq!(daily_reset_start_utc(at_reset), at_reset);
        assert!(!is_completed_for_current_window(
            RepeatMode::Daily,
            Some(before),
            at_reset
        ));
        assert!(is_completed_for_current_window(
            RepeatMode::Daily,
            Some(at_reset),
            at_reset + 120
        ));
    }

    #[test]
    fn weekly_reset_boundary_monday_0730_utc() {
        let monday_0730_utc = 1_700_465_400;
        assert_eq!(
            (monday_0730_utc - WEEKLY_RESET_OFFSET_SECONDS) % SECONDS_PER_WEEK,
            0
        );
        let before_reset = monday_0730_utc - 1;
        assert_eq!(
            weekly_reset_start_utc(before_reset),
            monday_0730_utc - SECONDS_PER_WEEK
        );
        assert_eq!(weekly_reset_start_utc(monday_0730_utc), monday_0730_utc);
        assert!(!is_completed_for_current_window(
            RepeatMode::Weekly,
            Some(before_reset),
            monday_0730_utc
        ));
        assert!(is_completed_for_current_window(
            RepeatMode::Weekly,
            Some(monday_0730_utc),
            monday_0730_utc + 3_600
        ));
    }

    #[test]
    fn always_repeat_never_marks_completed() {
        assert!(!is_completed_for_current_window(
            RepeatMode::Always,
            Some(1_700_006_400),
            1_700_006_401
        ));
    }

    #[test]
    fn cycle_schedule_wraps_across_midnight() {
        let schedule = EventSchedule::Cycle {
            offset_minutes: 0,
            interval_minutes: 180,
        };
        let midnight = 1_700_006_400;
        let now = midnight - 120;
        let timing = event_timing(&schedule, 15, now);
        assert_eq!(timing.next_start_utc, midnight);
        assert_eq!(timing.seconds_until_next, 120);
        assert_eq!(timing.active_start_utc, None);
    }

    #[test]
    fn fixed_schedule_active_window_across_midnight() {
        let schedule = EventSchedule::FixedUtcMinutes {
            minutes_of_day: vec![1_430, 360],
        };
        let midnight = 1_700_006_400;
        let now = midnight + 120;
        let timing = event_timing(&schedule, 20, now);
        assert_eq!(timing.active_start_utc, Some(midnight - 600));
        assert_eq!(timing.seconds_remaining_active, Some(480));
        assert_eq!(timing.next_start_utc, midnight + 360 * 60);
    }

    #[test]
    fn occurrences_in_window_handles_midnight_overlap_and_cycle() {
        let fixed = EventSchedule::FixedUtcMinutes {
            minutes_of_day: vec![1_425, 60],
        };
        let midnight = 1_700_006_400;
        let window = occurrences_in_window(&fixed, 30, midnight - 300, midnight + 7_200);
        assert_eq!(
            window,
            vec![
                (midnight - 900, midnight + 900),
                (midnight + 3_600, midnight + 5_400)
            ]
        );

        let cycle = EventSchedule::Cycle {
            offset_minutes: 30,
            interval_minutes: 120,
        };
        let cycle_win = occurrences_in_window(&cycle, 20, midnight, midnight + 14_400);
        assert_eq!(
            cycle_win,
            vec![
                (midnight + 1_800, midnight + 3_000),
                (midnight + 9_000, midnight + 10_200)
            ]
        );
    }
}
