//! Power transitions reconstructed from Windows System events, never from gaps.
use crate::windows::wide;
use std::ops::RangeInclusive;
use windows_sys::Win32::System::EventLog::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sleep,
    Hibernate,
    Off,
    Restart,
    Unexpected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub kind: Kind,
    pub start: u64,
    pub end: u64,
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Resume { start: u64, end: u64, state: u32 },
    Standby(u64),
    Awake(u64),
    ShutdownAction(u64, u32),
    Stop(u64),
    Boot(u64),
    Unclean(u64),
}

impl Event {
    fn time(self) -> u64 {
        match self {
            Self::Resume { end, .. } => end,
            Self::Standby(t)
            | Self::Awake(t)
            | Self::ShutdownAction(t, _)
            | Self::Stop(t)
            | Self::Boot(t)
            | Self::Unclean(t) => t,
        }
    }
}

fn periods(
    mut events: Vec<Event>,
    observed: &RangeInclusive<u64>,
    visible: &RangeInclusive<u64>,
) -> Vec<Span> {
    use Event::*;
    use Kind::*;
    events.retain(|e| observed.contains(&e.time()));
    // EvtQuery returns the newest entry first. Resolve ties after converting
    // FILETIME to seconds so the requested action always precedes the stop.
    events.sort_by_key(|e| {
        (
            e.time(),
            match e {
                ShutdownAction(..) => 0,
                Stop(_) => 1,
                Boot(_) => 2,
                _ => 3,
            },
        )
    });
    let mut result = vec![];
    let mut push = |kind, start, end| {
        if observed.contains(&start)
            && start <= *visible.end()
            && end >= *visible.start()
            && (end > start || kind == Unexpected)
        {
            result.push(Span { kind, start, end });
        }
    };
    let mut standby = None;
    let mut action = None;
    let mut stopped = None;
    let mut boot = None;
    for event in events {
        match event {
            // The troubleshooter supplies the actual transition times. The wall
            // clock on Kernel-Power 107 can still show the time before sleep.
            Resume { start, end, state } => {
                let kind = match state {
                    2..=4 => Sleep,
                    5 => Hibernate,
                    _ => continue,
                };
                push(kind, start, end);
                stopped = None;
            }
            Standby(t) => standby = Some(t),
            Awake(t) => {
                if let Some(start) = standby.take() {
                    push(Sleep, start, t);
                }
            }
            ShutdownAction(t, kind) => action = Some((t, kind)),
            Stop(t) => {
                standby = None;
                let restart = matches!(action.take(),Some((at,5)) if t-at<=120);
                stopped = Some((t, if restart { Restart } else { Off }));
            }
            Boot(t) => {
                standby = None;
                action = None;
                boot = Some(t);
                if let Some((start, kind)) = stopped.take() {
                    push(kind, start, t);
                }
            }
            Unclean(t) => {
                // Event 41 is written on the next boot. It doesn't date the failure.
                let at = boot.filter(|&b| t - b <= 120).unwrap_or(t);
                push(Unexpected, at, at);
                standby = None;
                stopped = None;
            }
        }
    }
    let failures: std::collections::BTreeSet<_> = result
        .iter()
        .filter(|s| s.kind == Unexpected)
        .map(|s| s.end)
        .collect();
    result.retain(|s| !matches!(s.kind, Off | Restart) || !failures.contains(&s.end));
    result.sort_by_key(|s| (s.start, s.end));
    result.dedup();
    result
}

pub(super) fn read(recorded: &RangeInclusive<u64>, visible: &RangeInclusive<u64>) -> Vec<Span> {
    if recorded.end() < visible.start() {
        return vec![];
    }
    let events = system_events(*recorded.start()).unwrap_or_default();
    periods(events, recorded, visible)
}

struct Handle(EVT_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            EvtClose(self.0);
        }
    }
}

fn system_events(from: u64) -> Option<Vec<Event>> {
    // Query only power events from the local System channel and only while our
    // own recorder has history. The final time filter uses payload times too.
    let ms = (super::now().saturating_sub(from) + 1) * 1000;
    let filter=wide(format!("*[System[TimeCreated[timediff(@SystemTime) <= {ms}] and (
        (Provider[@Name='Microsoft-Windows-Power-Troubleshooter'] and EventID=1) or
        (Provider[@Name='Microsoft-Windows-Kernel-General'] and (EventID=12 or EventID=13)) or
        (Provider[@Name='Microsoft-Windows-Kernel-Power'] and (EventID=41 or EventID=109 or EventID=506 or EventID=507))
    )]]"));
    let query = Handle(unsafe {
        EvtQuery(
            0,
            wide("System").as_ptr(),
            filter.as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        )
    });
    if query.0 == 0 {
        return None;
    }
    let fields = [
        "Event/System/EventID",
        "Event/System/TimeCreated/@SystemTime",
        "Event/EventData/Data[@Name='SleepTime']",
        "Event/EventData/Data[@Name='WakeTime']",
        "Event/EventData/Data[@Name='EffectiveState']",
        "Event/EventData/Data[@Name='TargetState']",
        "Event/EventData/Data[@Name='ShutdownActionType']",
        "Event/EventData/Data[@Name='StopTime']",
        "Event/EventData/Data[@Name='StartTime']",
    ]
    .map(wide);
    let paths = fields.each_ref().map(|s| s.as_ptr());
    let ctx = Handle(unsafe {
        EvtCreateRenderContext(paths.len() as u32, paths.as_ptr(), EvtRenderContextValues)
    });
    if ctx.0 == 0 {
        return None;
    }
    let mut events = vec![];
    for _ in 0..4096 {
        let mut raw = 0;
        let mut count = 0;
        if unsafe { EvtNext(query.0, 1, &mut raw, 1000, 0, &mut count) } == 0 {
            if std::io::Error::last_os_error().raw_os_error()
                != Some(windows_sys::Win32::Foundation::ERROR_NO_MORE_ITEMS as i32)
            {
                return None;
            }
            break;
        }
        let event = Handle(raw);
        let mut values = [EVT_VARIANT::default(); 9];
        let mut used = 0;
        let mut returned = 0;
        // Only scalar fields are requested. Unknown schema versions are skipped.
        if unsafe {
            EvtRender(
                ctx.0,
                event.0,
                EvtRenderEventValues,
                std::mem::size_of_val(&values) as u32,
                values.as_mut_ptr().cast(),
                &mut used,
                &mut returned,
            )
        } != 0
            && returned as usize == values.len()
            && let Some(e) = decode(&values)
        {
            events.push(e);
        }
    }
    Some(events)
}

#[allow(non_upper_case_globals)] // SDK constants in match patterns.
fn number(v: EVT_VARIANT) -> Option<u32> {
    // Windows specifies which member of the union is active in Type.
    unsafe {
        match v.Type as i32 {
            EvtVarTypeUInt16 => Some(u32::from(v.Anonymous.UInt16Val)),
            EvtVarTypeByte => Some(u32::from(v.Anonymous.ByteVal)),
            EvtVarTypeUInt32 | EvtVarTypeHexInt32 => Some(v.Anonymous.UInt32Val),
            _ => None,
        }
    }
}
fn second(v: EVT_VARIANT) -> Option<u64> {
    if v.Type != EvtVarTypeFileTime as u32 {
        return None;
    }
    let ticks = unsafe { v.Anonymous.FileTimeVal };
    (ticks / 10_000_000).checked_sub(11_644_473_600)
}

fn decode(v: &[EVT_VARIANT; 9]) -> Option<Event> {
    let at = second(v[1])?;
    Some(match number(v[0])? {
        1 => Event::Resume {
            start: second(v[2])?,
            end: second(v[3])?,
            state: number(v[4]).filter(|s| *s != 0).or_else(|| number(v[5]))?,
        },
        12 => Event::Boot(second(v[8]).unwrap_or(at)),
        13 => Event::Stop(second(v[7]).unwrap_or(at)),
        41 => Event::Unclean(at),
        109 => Event::ShutdownAction(at, number(v[6])?),
        506 => Event::Standby(at),
        507 => Event::Awake(at),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;
    use Kind::*;

    #[test]
    fn history_rejects_events_before_recording_and_keeps_full_sleep_when_zoomed() {
        let events = vec![
            Resume {
                start: 12,
                end: 86,
                state: 4,
            },
            Resume {
                start: 99,
                end: 101,
                state: 4,
            },
            Resume {
                start: 122,
                end: 190,
                state: 4,
            },
            Resume {
                start: 122,
                end: 190,
                state: 4,
            },
            Resume {
                start: 201,
                end: 210,
                state: 5,
            },
            Resume {
                start: 211,
                end: 212,
                state: 0,
            },
            Resume {
                start: 214,
                end: 213,
                state: 4,
            },
            Resume {
                start: 220,
                end: 301,
                state: 4,
            },
            Stop(29),
            Boot(115),
            Unclean(50),
        ];
        let sleep = Span {
            kind: Sleep,
            start: 122,
            end: 190,
        };
        assert_eq!(
            periods(events.clone(), &(100..=300), &(1..=310)),
            [
                sleep,
                Span {
                    kind: Hibernate,
                    start: 201,
                    end: 210
                }
            ]
        );
        assert_eq!(periods(events.clone(), &(100..=300), &(175..=200)), [sleep]);
        assert!(periods(events, &(100..=300), &(221..=300)).is_empty());
    }
    #[test]
    fn restart_action_and_stop_in_the_same_second_are_order_independent() {
        for pair in [
            [Stop(120), ShutdownAction(120, 5)],
            [ShutdownAction(120, 5), Stop(120)],
        ] {
            let events = vec![Boot(140), pair[0], pair[1]];
            assert_eq!(
                periods(events, &(100..=200), &(100..=200)),
                [Span {
                    kind: Restart,
                    start: 120,
                    end: 140
                }]
            );
        }
    }

    #[test]
    fn shutdown_and_restart_require_pairs_and_unclean_boot_does_not_invent_downtime() {
        let events = vec![
            Boot(140),
            Stop(120),
            ShutdownAction(118, 5),
            Standby(145),
            Awake(148),
            ShutdownAction(160, 6),
            Stop(162),
            Boot(400),
            Standby(600),
            Boot(710),
            Unclean(713),
            Awake(720),
            ShutdownAction(750, 5),
            Stop(751),
            Boot(790),
            Unclean(800),
            Stop(890),
        ];
        assert_eq!(
            periods(events, &(100..=900), &(100..=900)),
            [
                Span {
                    kind: Restart,
                    start: 120,
                    end: 140
                },
                Span {
                    kind: Sleep,
                    start: 145,
                    end: 148
                },
                Span {
                    kind: Off,
                    start: 162,
                    end: 400
                },
                Span {
                    kind: Unexpected,
                    start: 710,
                    end: 710
                },
                Span {
                    kind: Unexpected,
                    start: 790,
                    end: 790
                },
            ]
        );
    }
}
