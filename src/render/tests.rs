use super::static_layer::cache_path;
use super::*;
use crate::calendar::Holidays;
use crate::config::WallpaperMode;
use crate::platform::bluetooth_battery::BluetoothBattery;
use crate::platform::system_stats::SystemStats;
use std::fs;
use std::path::PathBuf;

const BUNDLED_LAYOUT: &str = include_str!("../../layouts/calendar-dashboard.xml");
const SAMPLE_DATA: &str = include_str!("../../examples/calendar-dashboard-data-v2.json");
const SIZES: [(u32, u32); 6] = [
    (1920, 1080),
    (2560, 1440),
    (1366, 768),
    (1024, 768),
    (1080, 1920),
    (768, 1366),
];

fn config(width: u32, height: u32) -> Config {
    Config {
        width,
        height,
        wallpaper_mode: WallpaperMode::PerMonitor,
        holidays: Holidays::default(),
    }
}

fn layout() -> Layout {
    crate::layout::source::parse_source(BUNDLED_LAYOUT).unwrap()
}

/// A day inside the sample data, so today's cell, events and weather are
/// all drawn.
fn clock(minute: u16) -> LocalDateTime {
    LocalDateTime {
        year: 2026,
        month: 12,
        day: 16,
        hour: 9,
        minute,
    }
}

fn snapshot(stale: bool) -> CalendarSnapshot {
    let mut snapshot = crate::data::parse_data(SAMPLE_DATA).unwrap();
    snapshot.stale = stale;
    snapshot
}

fn stats() -> SystemStats {
    SystemStats {
        cpu_percent: 42,
        memory_percent: 77,
        uptime_seconds: 93_784,
        ..SystemStats::default()
    }
}

/// A healthy device and one low enough for the warning colors.
fn batteries() -> Vec<BluetoothBattery> {
    vec![
        BluetoothBattery {
            name: "ヘッドホン".to_owned(),
            percent: 86,
            kind: crate::devices::DeviceKind::Headphones,
        },
        BluetoothBattery {
            name: "マウス".to_owned(),
            percent: 15,
            kind: crate::devices::DeviceKind::Mouse,
        },
    ]
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "wallpaper-dashboard-static-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn picture(
    config: &Config,
    layout: &Layout,
    calendar: Option<&CalendarSnapshot>,
    minute: u16,
    cache: Option<&Path>,
) -> (Vec<u8>, StaticLayerOutcome) {
    let batteries = batteries();
    let stats = stats();
    let input = RenderInput {
        config,
        calendar,
        clock: clock(minute),
        bluetooth_batteries: &batteries,
        system_stats: &stats,
        layout,
    };
    let (canvas, report) = compose(&input, cache).unwrap();
    (canvas.pixels, report.static_layer)
}

/// The old way: each component drawn whole, one after another.
fn one_pass_picture(
    config: &Config,
    layout: &Layout,
    calendar: Option<&CalendarSnapshot>,
) -> Vec<u8> {
    let batteries = batteries();
    let stats = stats();
    let input = RenderInput {
        config,
        calendar,
        clock: clock(0),
        bluetooth_batteries: &batteries,
        system_stats: &stats,
        layout,
    };
    let mut canvas = blank_canvas(&input);
    draw(&mut canvas, &input, Pass::Both).unwrap();
    canvas.pixels
}

#[test]
fn splitting_the_drawing_changes_no_pixel() {
    let layout = layout();
    for stale in [false, true] {
        let data = snapshot(stale);
        for calendar in [Some(&data), None] {
            for (width, height) in SIZES {
                let config = config(width, height);
                let (split, _) = picture(&config, &layout, calendar, 0, None);
                assert!(
                    split == one_pass_picture(&config, &layout, calendar),
                    "{width}x{height} stale={stale} data={}",
                    calendar.is_some()
                );
            }
        }
    }
}

/// The <week> elements of earlier layouts, and day cells of different
/// widths starting on Monday, also come out the same when split.
#[test]
fn week_elements_and_weighted_days_match_too() {
    let weighted = BUNDLED_LAYOUT
        .replacen(r#"gap="1.50%">"#, r#"gap="1.50%" week-start="monday">"#, 1)
        .replace(r#"week="0">"#, r#"week="0" weights="2 2 2 2 2 1 1">"#)
        .replace(
            r#"week="1">"#,
            r#"week="1" day-offset="2" day-count="3" weights="1 2 3">"#,
        );
    let data = snapshot(false);
    for source in [include_str!("../layout/testdata/weeks-v2.xml"), &weighted] {
        let layout = crate::layout::source::parse_source(source).unwrap();
        for (width, height) in [(1920, 1080), (1080, 1920), (3840, 2160)] {
            let config = config(width, height);
            let (split, _) = picture(&config, &layout, Some(&data), 0, None);
            assert!(
                split == one_pass_picture(&config, &layout, Some(&data)),
                "{width}x{height}"
            );
        }
    }
}

/// The components written without anything inside stand for the same
/// elements the bundled layout writes out, so both draw the same picture.
#[test]
fn short_forms_draw_what_they_stand_for() {
    let short =
        crate::layout::source::parse_source(include_str!("../layout/testdata/weeks-v2.xml"))
            .unwrap();
    let written = layout();
    let data = snapshot(false);
    for (width, height) in [(1920, 1080), (3840, 2160)] {
        let config = config(width, height);
        let (short, _) = picture(&config, &short, Some(&data), 0, None);
        let (written, _) = picture(&config, &written, Some(&data), 0, None);
        assert!(short == written, "{width}x{height}");
    }
}

/// A sky panel so short that each row's divider and label overlap the
/// digits of the row above.
#[test]
fn a_cramped_sky_panel_matches_too() {
    let source = BUNDLED_LAYOUT
        .replace(r#"<row weight="348""#, r#"<row weight="30""#)
        .replace(
            r#"<sky weight="2" title="今日の空" font-size="1.80%""#,
            r#"<sky weight="2" title="今日の空" font-size="4.00%""#,
        );
    let layout = crate::layout::source::parse_source(&source).unwrap();
    let data = snapshot(false);
    for (width, height) in [(1920, 1080), (3840, 2160)] {
        let config = config(width, height);
        let (split, _) = picture(&config, &layout, Some(&data), 0, None);
        assert!(
            split == one_pass_picture(&config, &layout, Some(&data)),
            "{width}x{height}"
        );
    }
}

#[test]
fn the_cached_layer_gives_the_same_picture() {
    let scratch = Scratch::new("same");
    let layout = layout();
    let data = snapshot(false);
    for (width, height) in SIZES {
        let config = config(width, height);
        let (uncached, outcome) = picture(&config, &layout, Some(&data), 0, None);
        assert_eq!(outcome, StaticLayerOutcome::Uncached);
        let (created, outcome) = picture(&config, &layout, Some(&data), 0, Some(&scratch.0));
        assert_eq!(
            outcome,
            StaticLayerOutcome::Created("no cache file".to_owned())
        );
        let (loaded, outcome) = picture(&config, &layout, Some(&data), 0, Some(&scratch.0));
        assert_eq!(outcome, StaticLayerOutcome::Loaded);
        assert!(created == uncached, "{width}x{height} created");
        assert!(loaded == uncached, "{width}x{height} loaded");
        // A later minute reuses the layer and still matches a full drawing.
        let (later, outcome) = picture(&config, &layout, Some(&data), 1, Some(&scratch.0));
        assert_eq!(outcome, StaticLayerOutcome::Loaded);
        assert!(later == picture(&config, &layout, Some(&data), 1, None).0);
    }
    // One file per screen size.
    for (width, height) in SIZES {
        assert!(cache_path(&scratch.0, width, height).is_file());
    }
}

#[test]
fn a_changed_layout_or_damaged_file_is_drawn_again() {
    let scratch = Scratch::new("stale");
    let layout = layout();
    let config = config(1920, 1080);
    let path = cache_path(&scratch.0, 1920, 1080);
    picture(&config, &layout, None, 0, Some(&scratch.0));

    let mut recolored = layout.clone();
    recolored.panel = [1, 2, 3];
    let (pixels, outcome) = picture(&config, &recolored, None, 0, Some(&scratch.0));
    assert_eq!(
        outcome,
        StaticLayerOutcome::Created("layout, font or program changed".to_owned())
    );
    assert!(pixels == picture(&config, &recolored, None, 0, None).0);

    let bytes = fs::read(&path).unwrap();
    fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
    let (pixels, outcome) = picture(&config, &recolored, None, 0, Some(&scratch.0));
    assert_eq!(
        outcome,
        StaticLayerOutcome::Created("cache file is damaged".to_owned())
    );
    assert!(pixels == picture(&config, &recolored, None, 0, None).0);

    fs::write(&path, b"not a picture").unwrap();
    let (_, outcome) = picture(&config, &recolored, None, 0, Some(&scratch.0));
    assert_eq!(
        outcome,
        StaticLayerOutcome::Created("cache file is damaged".to_owned())
    );
    let (_, outcome) = picture(&config, &recolored, None, 0, Some(&scratch.0));
    assert_eq!(outcome, StaticLayerOutcome::Loaded);
}

#[test]
fn an_unwritable_cache_folder_still_draws() {
    let scratch = Scratch::new("blocked");
    // A file where the folder should be.
    fs::write(&scratch.0, b"").unwrap();
    let layout = layout();
    let config = config(1366, 768);
    let (pixels, outcome) = picture(&config, &layout, None, 0, Some(&scratch.0));
    assert!(
        matches!(outcome, StaticLayerOutcome::NotSaved(_)),
        "{outcome:?}"
    );
    assert!(pixels == picture(&config, &layout, None, 0, None).0);
    let _ = fs::remove_file(&scratch.0);
}

fn report(
    config: &Config,
    layout: &Layout,
    calendar: Option<&CalendarSnapshot>,
    cache: Option<&Path>,
) -> (Vec<u8>, RenderReport) {
    let batteries = batteries();
    let stats = stats();
    let input = RenderInput {
        config,
        calendar,
        clock: clock(0),
        bluetooth_batteries: &batteries,
        system_stats: &stats,
        layout,
    };
    let (canvas, report) = compose(&input, cache).unwrap();
    (canvas.pixels, report)
}

#[test]
fn unchanged_text_is_copied_and_changed_text_is_drawn() {
    let scratch = Scratch::new("text");
    let layout = layout();
    let config = config(1920, 1080);
    let mut data = snapshot(false);
    let (uncached, _) = report(&config, &layout, Some(&data), None);

    let (first, first_report) = report(&config, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(first_report.text_reused, 0);
    assert!(first_report.text_drawn > 20, "{}", first_report.text_drawn);
    assert!(first_report.text_not_saved.is_none());
    assert!(first == uncached);
    assert!(super::text_cache::cache_path(&scratch.0, 1920, 1080).is_file());

    let (second, second_report) = report(&config, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(second_report.text_drawn, 0);
    assert_eq!(second_report.text_reused, first_report.text_drawn);
    assert!(second == uncached);

    // One new headline: only that string is drawn by Windows.
    data.news[0] = "テスト用の新しい見出し".to_owned();
    let (changed, changed_report) = report(&config, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(changed_report.text_drawn, 1);
    assert!(changed == report(&config, &layout, Some(&data), None).0);

    // A damaged file is ignored and written again.
    fs::write(
        super::text_cache::cache_path(&scratch.0, 1920, 1080),
        b"WDTC broken",
    )
    .unwrap();
    let (redrawn, redrawn_report) = report(&config, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(redrawn_report.text_reused, 0);
    assert!(redrawn == changed);
    let (_, again) = report(&config, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(again.text_drawn, 0);
}

#[test]
fn monitors_of_different_sizes_keep_their_own_text() {
    let scratch = Scratch::new("monitors");
    let layout = layout();
    let data = snapshot(false);
    let small = config(1920, 1080);
    let large = config(2560, 1440);
    // One update run draws both monitors, one after the other.
    report(&small, &layout, Some(&data), Some(&scratch.0));
    report(&large, &layout, Some(&data), Some(&scratch.0));
    let (_, small_again) = report(&small, &layout, Some(&data), Some(&scratch.0));
    let (_, large_again) = report(&large, &layout, Some(&data), Some(&scratch.0));
    assert_eq!(small_again.text_drawn, 0);
    assert_eq!(large_again.text_drawn, 0);
}

#[test]
fn old_leftover_files_are_removed_and_recent_ones_kept() {
    let scratch = Scratch::new("leftovers");
    fs::create_dir_all(&scratch.0).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7_200);
    let make = |name: &str, aged: bool| {
        let path = scratch.0.join(name);
        fs::write(&path, b"x").unwrap();
        if aged {
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        path
    };
    let stale_temp = make("static-1920x1080.rgb.123.tmp", true);
    let old_text = make("text.bin", true);
    let fresh_temp = make("text-1920x1080.bin.456.tmp", false);
    let other = make("notes.tmp", true);
    super::static_layer::remove_leftovers(&scratch.0);
    assert!(!stale_temp.exists());
    assert!(!old_text.exists());
    assert!(fresh_temp.exists());
    assert!(other.exists());
}

#[test]
fn a_cache_file_of_the_wrong_size_is_not_used() {
    let scratch = Scratch::new("size");
    let layout = layout();
    let config = config(1366, 768);
    fs::create_dir_all(&scratch.0).unwrap();
    fs::write(cache_path(&scratch.0, 1366, 768), vec![0u8; 1_000]).unwrap();
    let (pixels, outcome) = picture(&config, &layout, None, 0, Some(&scratch.0));
    assert_eq!(
        outcome,
        StaticLayerOutcome::Created("cache file is damaged".to_owned())
    );
    assert!(pixels == picture(&config, &layout, None, 0, None).0);
}
