use super::*;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    io::{self, Read, Write},
    path::Path,
};
const MAX_RAW: u64 = 16 * 1024 * 1024;
const MINUTE: u64 = 60;
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

fn encode(block: &Block) -> Result<Vec<u8>> {
    let raw = postcard::to_allocvec(block)?;
    if raw.len() as u64 > MAX_RAW {
        return Err(io::Error::other("metrics block too large").into());
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw)?;
    Ok(encoder.finish()?)
}
fn decode(data: &[u8]) -> Result<Block> {
    let mut bytes = Vec::new();
    ZlibDecoder::new(data)
        .take(MAX_RAW + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_RAW {
        return Err(io::Error::other("invalid block length").into());
    }
    Ok(postcard::from_bytes(&bytes)?)
}
fn read_block(data: &[u8]) -> Option<Block> {
    decode(data).ok()
}
fn save(db: &Connection, stamp: u64, step: u64, block: &Block) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO blocks VALUES (?1,?2,?3)",
        params![stamp, step, encode(block)?],
    )?;
    Ok(())
}
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// A minute of raw frames shares one compressed stream. Only merge complete UTC buckets.
fn compact(db: &Connection, step: u64, width: u64, cutoff: u64) -> Result<()> {
    let mut list = db
        .prepare("SELECT DISTINCT stamp/?1*?1 FROM blocks WHERE step=?2 AND stamp<?3 ORDER BY 1")?;
    let groups = list
        .query_map(params![width, step, cutoff / width * width], |r| {
            r.get::<_, u64>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // After a clock rollback the destination may already contain an older pass.
    let mut stmt =db.prepare("SELECT payload FROM blocks WHERE (stamp>=?1 AND stamp<?2 AND step=?3) OR (stamp=?1 AND step=?4)")?;
    for stamp in groups {
        let mut frame = Frame::new();
        let bounds = params![stamp, stamp + width, step];
        let mut rows = stmt.query(params![stamp, stamp + width, step, width])?;
        while let Some(row) = rows.next()? {
            // A broken stream is a gap for this block only. SQL failures still abort the transaction.
            let Some(block) = read_block(&row.get::<_, Vec<u8>>(0)?) else {
                continue;
            };
            for sample in block.into_values() {
                for (key, stats) in sample {
                    merge(frame.entry(key).or_default(), stats);
                }
            }
        }
        db.execute(
            "DELETE FROM blocks WHERE stamp>=?1 AND stamp<?2 AND step=?3",
            bounds,
        )?;
        if !frame.is_empty() {
            save(db, stamp, width, &[(stamp, frame)].into())?;
        }
    }
    Ok(())
}

fn make_room(db: &Connection) -> Result<()> {
    let limit = db.query_row("PRAGMA max_page_count", [], |row| row.get::<_, u64>(0))?;
    let pages = db.query_row("PRAGMA page_count", [], |row| row.get::<_, u64>(0))?;
    while pages
        .saturating_sub(db.query_row("PRAGMA freelist_count", [], |row| row.get::<_, u64>(0))?)
        >= limit * 7 / 8
    {
        if db.execute(
            "DELETE FROM blocks WHERE stamp IN (SELECT stamp FROM blocks ORDER BY stamp LIMIT 32)",
            [],
        )? == 0
        {
            break;
        }
    }
    Ok(())
}

pub(super) struct Store(Connection, Option<(u64, u32)>);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA page_size=4096;PRAGMA auto_vacuum=FULL;
            PRAGMA max_page_count=32768;
            CREATE TABLE IF NOT EXISTS blocks(stamp INTEGER NOT NULL, step INTEGER NOT NULL, payload BLOB NOT NULL, PRIMARY KEY(stamp,step));")?;
        Ok(Self(db, None))
    }
    pub fn write(&mut self, now: u64, days: u32, batch: &Block) -> Result<()> {
        if !matches!(days, 1 | 7 | 30) {
            return Err(io::Error::other("invalid retention").into());
        }
        let tx = self.0.transaction()?;
        make_room(&tx)?;
        // Raw and previously compacted data can coexist when the wall clock goes backwards.
        let mut entries = batch.iter().peekable();
        while let Some((&at, _)) = entries.peek().copied() {
            let stamp = at / MINUTE * MINUTE;
            let stored: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT payload FROM blocks WHERE stamp=?1 AND step=1",
                    [stamp],
                    |r| r.get(0),
                )
                .optional()?;
            let mut minute = stored.as_deref().and_then(read_block).unwrap_or_default();
            while let Some((&time, frame)) = entries.next_if(|(time, _)| **time < stamp + MINUTE) {
                minute.insert(time, frame.clone());
            }
            save(&tx, stamp, 1, &minute)?;
        }
        let interval = (now / MINUTE, days);
        if self.1 != Some(interval) {
            let expires = now.saturating_sub(DAY * u64::from(days));
            tx.execute("DELETE FROM blocks WHERE stamp+max(60,step)<=?1", [expires])?;
            for (step, width, age) in [(1, MINUTE, HOUR), (MINUTE, 900, DAY), (900, HOUR, 7 * DAY)]
            {
                compact(&tx, step, width, now.saturating_sub(age))?;
            }
        }
        tx.commit()?;
        self.1 = Some(interval);
        Ok(())
    }
}

// When zoomed into a sleep, the earlier measurement that proves we were
// recording may be outside the chart. Skip damaged blocks, stopping at
// the first decodable machine sample rather than loading all older data.
fn first_before(db: &Connection, before: u64) -> Result<Option<u64>> {
    let mut statement =
        db.prepare("SELECT step,payload FROM blocks WHERE stamp<?1 ORDER BY stamp")?;
    let mut rows = statement.query([before])?;
    while let Some(row) = rows.next()? {
        let width: u64 = row.get(0)?;
        if let Some(block) = read_block(&row.get::<_, Vec<u8>>(1)?)
            && let Some((&ts, _)) = block
                .iter()
                .find(|(_, frame)| frame.get("").is_some_and(|s| s[1].count > 0))
        {
            return Ok(Some(ts.saturating_add(width.saturating_sub(1))));
        }
    }
    Ok(None)
}

// Copy blobs out under a short read lock. Decompress only on the UI's worker thread.
pub fn read(path: &Path, end: u64, range: usize, app: &str) -> Result<Series> {
    // Older samples have already been merged into fixed UTC blocks. Include the
    // first overlapping block in full and never split one across chart intervals.
    let (span, step, resolution) = [
        (5 * MINUTE, 1, 1),
        (HOUR, 10, 1),
        (DAY, 300, MINUTE),
        (7 * DAY, 1800, 900),
        (30 * DAY, 7200, HOUR),
    ][range];
    let from = end.saturating_sub(span - 1) / resolution * resolution;
    let period = from..=end;
    let start = if resolution == 1 {
        from
    } else {
        from / step * step
    };
    let count = (end - start) / step + 1;
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let snapshot = db.unchecked_transaction()?;
    let cutoff = from / MINUTE * MINUTE;
    let mut first = first_before(&snapshot, cutoff)?.unwrap_or(u64::MAX);
    let mut statement = snapshot
        .prepare("SELECT step,payload FROM blocks WHERE stamp>=?1 AND stamp<=?2 ORDER BY stamp")?;
    let blocks = statement
        .query_map(params![cutoff, end], |row| {
            Ok((row.get::<_, u64>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(statement);
    snapshot.commit()?;
    let mut points = vec![[Stat::default(); 4]; count as usize];
    let mut total = [Stat::default(); 4];
    let mut apps = Frame::new();
    let mut recorded = 0u32;
    let mut last = 0;
    for (width, block) in blocks {
        let Some(block) = read_block(&block) else {
            continue;
        };
        for (ts, frame) in block {
            if ts <= end && frame.get("").is_some_and(|s| s[1].count > 0) {
                // Inside an aggregate we no longer know which second was first.
                first = first.min(ts.saturating_add(width.saturating_sub(1)));
                last = last.max(ts);
            }
            if !period.contains(&ts) {
                continue;
            }
            if let Some(stats) = frame.get(app) {
                merge(&mut points[((ts - start) / step) as usize], *stats);
                merge(&mut total, *stats);
            }
            for (name, values) in frame {
                if name.is_empty() {
                    // Machine RAM is sampled even on startup, when rate counters lack a baseline.
                    recorded = recorded.saturating_add(values[1].count);
                } else {
                    merge(apps.entry(name).or_default(), values);
                }
            }
        }
    }
    Ok(Series {
        timeline: Timeline {
            observed: (first <= last).then_some(first..=last),
            ..Default::default()
        },
        apps,
        recorded,
        period,
        start,
        step,
        points,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn memory() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }
    #[test]
    fn regression_clock_rollback_keeps_new_and_old_samples() {
        let mut db = memory();
        db.write(10860, 7, &[(7200, frame(1))].into()).unwrap();
        db.write(3600, 7, &[(3600, frame(2))].into()).unwrap();
        assert_eq!(db.read_all().get(&3600), Some(&(1, frame(2))));
        db.write(7200, 7, &[(7200, frame(9))].into()).unwrap();
        db.write(10860, 7, &Block::new()).unwrap();
        let data = db.read_all();
        assert_eq!(
            data[&7200].1[""][0],
            Stat {
                count: 2,
                sum: 10,
                peak: 9
            }
        );
    }
    #[test]
    fn regression_bad_history_does_not_prevent_later_flushes() {
        let mut db = memory();
        db.0.execute("INSERT INTO blocks VALUES(60,1,x'04')", [])
            .unwrap();
        let _ = db.write(DAY, 7, &[(DAY, frame(1))].into());
        db.write(DAY + 15, 7, &[(DAY + 15, frame(2))].into())
            .unwrap();
        assert_eq!(db.read_all()[&(DAY + 15)], (1, frame(2)));
    }
    #[test]
    fn power_history_is_bounded_by_machine_samples_even_when_zoomed_or_compacted() {
        let path = std::env::temp_dir().join(format!("Dispecher-{}-power.db", std::process::id()));
        assert!(!path.exists());
        let mut db = Store::open(&path).unwrap();
        let base = 40 * DAY;
        let end = base + 1200;
        let empty = read(&path, end, 4, "").unwrap().timeline.observed;
        db.write(end, 7, &[(base + 32, frame(7)), (end - 6, frame(8))].into())
            .unwrap();
        let day = read(&path, end, 4, "").unwrap();
        let zoom = read(&path, end, 0, "absent.exe").unwrap();
        db.0.execute("INSERT INTO blocks VALUES (?1,1,x'04')", [base - 60])
            .unwrap();
        let recovered = read(&path, end, 0, "").unwrap();
        db.write(base + DAY + 900, 7, &Block::new()).unwrap();
        let old = read(&path, base + DAY + 900, 4, "").unwrap();
        drop(db);
        std::fs::remove_file(path).unwrap();
        assert_eq!(empty, None);
        assert_eq!(day.timeline.observed, Some(base + 32..=end - 6));
        assert_eq!(zoom.timeline.observed, day.timeline.observed);
        assert_eq!(zoom.recorded, 1);
        assert_eq!(recovered.timeline.observed, Some(base + 32..=end - 6));
        assert_eq!(old.timeline.observed, Some(base + 899..=base + 1140));
    }

    #[test]
    fn regression_chart_does_not_lose_the_first_partial_interval() {
        let file = std::env::temp_dir().join(format!("Dispecher-{}-period.db", std::process::id()));
        assert!(!file.exists());
        let mut db = Store::open(&file).unwrap();
        let end = DAY * 40;
        let batch = [
            end - 30 * DAY + HOUR,
            end - 7 * DAY + 900,
            end - DAY + 60,
            end - HOUR + 1,
            end,
        ]
        .map(|t| (t, frame(42)))
        .into();
        db.write(end, 30, &batch).unwrap();
        let charts =
            [4, 3, 2, 1].map(|range| read(&file, end, range, "demo.exe").unwrap().total[0].count);
        drop(db);
        std::fs::remove_file(file).unwrap();
        assert_eq!(charts, [5, 4, 3, 2]);
    }
    #[test]
    fn aging_preserves_gaps_counts_and_spikes_through_all_tiers() {
        let mut db = memory();
        let base = DAY * 40;
        let mut missing = frame(5);
        missing.remove("demo.exe");
        missing.get_mut("").unwrap()[3] = Stat::default();
        let batch = [
            (base, frame(10)),
            (base + 59, missing),
            (base + 60, frame(85)),
            (base + 61, frame(4)),
        ]
        .into();
        db.write(base + HOUR + 59, 30, &batch).unwrap();
        assert_eq!(db.read_all().len(), 4);
        db.write(base + HOUR + 60, 30, &Block::new()).unwrap();
        let data = db.read_all();
        assert_eq!(data.len(), 3);
        assert_eq!(data[&base].0, 60);
        assert_eq!(
            data[&base].1[""][0],
            Stat {
                sum: 15,
                count: 2,
                peak: 10
            }
        );
        assert_eq!(data[&base].1[""][3].count, 1);
        assert_eq!(data[&base].1["demo.exe"][0].count, 1);
        for (elapsed, width) in [(DAY + 900, 900), (7 * DAY + HOUR, HOUR)] {
            db.write(base + elapsed, 30, &Block::new()).unwrap();
            let data = db.read_all();
            assert_eq!(data.len(), 1);
            assert_eq!(data[&base].0, width);
            assert_eq!(
                data[&base].1["demo.exe"][1],
                Stat {
                    sum: 99,
                    count: 3,
                    peak: 85
                }
            );
        }
        db.write(base, 30, &[(base, frame(44))].into()).unwrap();
        let existing: Vec<u8> =
            db.0.query_row(
                "SELECT payload FROM blocks WHERE stamp=?1 AND step=?2",
                params![base, HOUR],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(decode(&existing).unwrap()[&base]["demo.exe"][1].peak, 85);
        db.write(base + 8 * DAY, 30, &Block::new()).unwrap();
        assert_eq!(
            db.read_all()[&base].1["demo.exe"][1],
            Stat {
                count: 4,
                sum: 143,
                peak: 85
            }
        );
    }
    #[test]
    fn expiry_applies_on_shortening_and_does_not_restore_lost_data() {
        let mut db = memory();
        let now = 40 * DAY;
        let batch = [0, 1, 6, 8, 29, 31]
            .map(|d| (now - d * DAY, frame(d)))
            .into();
        let empty = Block::new();
        for (days, expected) in [(30, 5), (7, 3), (1, 2), (30, 2)] {
            db.write(
                now,
                days,
                if days == 30 && expected == 5 {
                    &batch
                } else {
                    &empty
                },
            )
            .unwrap();
            assert_eq!(db.read_all().len(), expected);
        }
        assert!(db.write(now, 0, &Block::new()).is_err());
        assert_eq!(db.read_all().len(), 2);
    }
    #[test]
    fn failed_aggregate_write_rolls_back_compaction() {
        let mut db = memory();
        db.write(60, 7, &[(60, frame(7))].into()).unwrap();
        db.0.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON blocks WHEN new.step=60 BEGIN SELECT RAISE(ABORT,'write failure'); END;").unwrap();
        assert!(db.write(DAY, 7, &[(DAY, frame(3))].into()).is_err());
        assert_eq!(db.read_all(), [(60, (1, frame(7)))].into());
    }
    #[test]
    fn size_budget_evicts_oldest_first() {
        let mut db = memory();
        db.0.execute_batch("PRAGMA max_page_count=32").unwrap();
        for t in 0..28 {
            db.0.execute("INSERT INTO blocks VALUES(?1,1,zeroblob(3600))", [t * 60])
                .unwrap();
        }
        db.write(29 * 60, 1, &[(29 * 60, frame(7))].into()).unwrap();
        let range =
            db.0.query_row("SELECT min(stamp),max(stamp) FROM blocks", [], |row| {
                Ok((row.get::<_, u64>(0)?, row.get::<_, u64>(1)?))
            })
            .unwrap();
        assert!(range.0 > 0);
        assert_eq!(range.1, 29 * 60);
    }
    #[test]
    fn rolling_ranges_keep_the_first_compressed_sample_and_place_peaks_in_their_time_slot() {
        let path = std::env::temp_dir().join(format!("Dispecher-{}-slots.db", std::process::id()));
        assert!(!path.exists());
        let mut db = Store::open(&path).unwrap();
        let base = 40 * DAY;
        let end = base + 29;
        let cases = [
            (2, DAY, MINUTE, base - 2 * HOUR + 45),
            (3, 7 * DAY, 900, base - 2 * DAY + 899),
            (4, 30 * DAY, HOUR, base - 10 * DAY + 3599),
        ];
        let mut batch = Block::new();
        for (range, span, _, peak_time) in cases {
            let at_start = base - span;
            let mut first = frame(5);
            let mut app = first.remove("demo.exe").unwrap();
            app[3] = Stat::default();
            first.insert(format!("early{range}.exe"), app);
            first.get_mut("").unwrap()[0] = Stat::default();
            batch.insert(at_start + 45, first);
            batch.insert(peak_time, frame(100 + range as u64));
        }
        // One raw sample inside the window and one beyond it.
        batch.insert(end, frame(1));
        batch.insert(end + 1, frame(999));
        db.write(end, 30, &batch).unwrap();
        let charts = cases.map(|(range, _, _, _)| read(&path, end, range, "demo.exe").unwrap());
        drop(db);
        std::fs::remove_file(path).unwrap();
        for ((range, span, width, peak_time), chart) in cases.into_iter().zip(charts) {
            let hit = chart
                .points
                .iter()
                .position(|v| v[0].peak == 100 + range as u64)
                .unwrap();
            let (left, right) = chart.interval(hit);
            assert!(
                (left..=right).contains(&peak_time),
                "range {range}, {peak_time} outside {left}..={right}"
            );
            assert_eq!(chart.interval(0).0, base - span);
            assert_eq!(chart.interval(chart.points.len() - 1).1, end);
            assert!(left.is_multiple_of(width) && (right + 1).is_multiple_of(width));
            assert_eq!(chart.apps[&format!("early{range}.exe")][1].count, 1);
            assert_eq!(chart.recorded, 2 * (range as u32 - 1) + 1);
            assert!(chart.total[0].peak < 999);
        }
    }

    #[test]
    fn read_only_chart_weights_actual_samples_keeps_gaps_and_drops_other_apps() {
        let path = std::env::temp_dir().join(format!("Dispecher-{}-chart.db", std::process::id()));
        assert!(!path.exists());
        let mut db = Store::open(&path).unwrap();
        let now = 40 * DAY + 299;
        let mut other = frame(99);
        other.remove("demo.exe");
        other.insert("another.exe".into(), frame(99)[""]);
        let t = now - 2 * HOUR - 299;
        db.write(
            now,
            7,
            &[
                (t, frame(5)),
                (t + 1, frame(10)),
                (t + 61, frame(90)),
                (now - 5, frame(3)),
                (now - 4, other),
                (now, frame(1)),
            ]
            .into(),
        )
        .unwrap();
        let day = read(&path, now, 2, "demo.exe").unwrap();
        let recent = read(&path, now, 0, "").unwrap();
        drop(db);
        std::fs::remove_file(&path).unwrap();
        assert!(read(&path, now, 0, "").is_err() && !path.exists());
        assert_eq!(
            day.apps.keys().map(String::as_str).collect::<Vec<_>>(),
            ["another.exe", "demo.exe"]
        );
        assert_eq!(
            day.recorded, 6,
            "all recorded seconds, including the other EXE"
        );
        assert_eq!(day.apps.len(), 2, "machine must not be ranked");
        assert_eq!(
            day.apps["another.exe"][2],
            Stat {
                count: 1,
                sum: 99,
                peak: 99
            }
        );
        assert_eq!(
            day.apps["demo.exe"][0],
            Stat {
                count: 5,
                sum: 109,
                peak: 90
            }
        );
        assert_eq!(recent.recorded, 3);
        assert_eq!(
            recent.apps["demo.exe"][0],
            Stat {
                count: 2,
                sum: 4,
                peak: 3
            }
        );
        assert_eq!(
            day.total[0],
            Stat {
                count: 5,
                sum: 109,
                peak: 90
            }
        );
        assert_eq!(
            day.points[((t - day.start) / day.step) as usize][0],
            Stat {
                count: 3,
                sum: 105,
                peak: 90
            }
        );
        assert_eq!(recent.total[3].count, 3);
        assert_eq!(recent.points.len(), 300);
        assert_eq!(recent.points[295][0].peak, 99);
        assert_eq!(recent.points[296][1].count, 0);
    }
    fn frame(n: u64) -> Frame {
        [
            (
                "".into(),
                [Stat {
                    sum: n,
                    count: 1,
                    peak: n,
                }; 4],
            ),
            (
                "demo.exe".into(),
                [Stat {
                    sum: n,
                    count: 1,
                    peak: n,
                }; 4],
            ),
        ]
        .into()
    }
    #[test]
    fn fresh_seconds_survive_restart_and_compress_repeating_processes() {
        let path =
            std::env::temp_dir().join(format!("Dispecher-{}-samples.db", std::process::id()));
        assert!(!path.exists());
        let mut batch = Block::new();
        for sec in 600..660 {
            let mut rows = frame(125);
            for i in 0..100 {
                rows.insert(format!("example-{i}.exe"), frame(25)[""]);
            }
            batch.insert(sec, rows);
        }
        let mut log = Store::open(&path).unwrap();
        log.write(659, 1, &batch).unwrap();
        drop(log);
        let mut log = Store::open(&path).unwrap();
        log.write(660, 1, &[(659, frame(150)), (660, frame(40))].into())
            .unwrap();
        let data = log.read_all();
        drop(log);
        let size = path.metadata().unwrap().len();
        std::fs::remove_file(path).unwrap();
        assert_eq!(data.len(), 61);
        assert!(
            size < 32 * 1024,
            "one minute of repeated values occupied {size} bytes"
        );
        assert_eq!(data[&600].1["example-12.exe"][0].sum, 25);
        assert_eq!(data[&659], (1, frame(150)));
        assert_eq!(data[&660], (1, frame(40)));
    }
    impl Store {
        fn read_all(&self) -> BTreeMap<u64, (u64, Frame)> {
            let mut out = BTreeMap::new();
            let mut stmt = self.0.prepare("SELECT step,payload FROM blocks").unwrap();
            let mut rows = stmt.query([]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                let step: u64 = row.get(0).unwrap();
                for (ts, frame) in decode(&row.get::<_, Vec<u8>>(1).unwrap()).unwrap() {
                    assert!(out.insert(ts, (step, frame)).is_none());
                }
            }
            out
        }
    }
}
