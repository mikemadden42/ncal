//! Runs the binaries and checks their output.

use std::process::{Command, Output};

const NCAL: &str = env!("CARGO_BIN_EXE_ncal");
const CAL: &str = env!("CARGO_BIN_EXE_cal");

fn run(program: &str, locale: &str, args: &[&str]) -> Output {
    Command::new(program)
        .args(args)
        .env("LC_ALL", locale)
        .output()
        .unwrap_or_else(|e| panic!("{program}: {e}"))
}

#[track_caller]
fn check(program: &str, args: &[&str], expected: &str) {
    let output = run(program, "C", args);
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert!(output.status.success());
}

#[track_caller]
fn check_error(program: &str, args: &[&str], expected: &str) {
    let output = run(program, "C", args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(expected), "{stderr}");
    assert!(output.stdout.is_empty());
    assert_eq!(output.status.code(), Some(64));
}

#[test]
fn ncal_month_of_the_british_switch() {
    check(
        NCAL,
        &["-w", "9", "1752"],
        concat!(
            "    September 1752    \n",
            "Mo    18 25         \n",
            "Tu  1 19 26         \n",
            "We  2 20 27         \n",
            "Th 14 21 28         \n",
            "Fr 15 22 29         \n",
            "Sa 16 23 30         \n",
            "Su 17 24            \n",
            "      38 39         \n",
        ),
    );
}

/// Unlike the original, which only knows about the switch as `cal`.
#[test]
fn cal_mode_obeys_the_british_switch() {
    let expected = concat!(
        "   September 1752     \n",
        "Su Mo Tu We Th Fr Sa  \n",
        "       1  2 14 15 16  \n",
        "17 18 19 20 21 22 23  \n",
        "24 25 26 27 28 29 30  \n",
        "                      \n",
        "                      \n",
        "                      \n",
    );
    check(CAL, &["9", "1752"], expected);
    check(NCAL, &["-C", "9", "1752"], expected);
}

#[test]
fn cal_day_of_year() {
    check(
        CAL,
        &["-j", "12", "2024"],
        concat!(
            "       December 2024         \n",
            " Su  Mo  Tu  We  Th  Fr  Sa  \n",
            "336 337 338 339 340 341 342  \n",
            "343 344 345 346 347 348 349  \n",
            "350 351 352 353 354 355 356  \n",
            "357 358 359 360 361 362 363  \n",
            "364 365 366                  \n",
            "                             \n",
        ),
    );
}

fn titles(args: &[&str]) -> String {
    let output = run(NCAL, "C", args);
    assert!(output.status.success());
    let out = String::from_utf8(output.stdout).unwrap();
    out.lines().next().unwrap().trim().to_owned()
}

#[test]
fn surrounding_months() {
    assert_eq!(
        titles(&["-3", "1", "2024"]),
        "December 2023     January 2024      February 2024"
    );
    assert_eq!(
        titles(&["-A1", "-d", "2024-02"]),
        "February 2024     March 2024"
    );
    assert_eq!(
        titles(&["-B1", "feb", "2024"]),
        "January 2024      February 2024"
    );
    assert_eq!(titles(&["-m", "3p", "-d", "2024-02"]), "March 2023");
    assert_eq!(titles(&["-m", "8", "1999"]), "August 1999");
}

/// Unlike the original, which counts characters rather than columns.
#[cfg(target_vendor = "apple")]
#[test]
fn wide_characters_take_two_columns() {
    let output = run(NCAL, "ja_JP.UTF-8", &["-w", "-A1", "5", "2000"]);
    let out = String::from_utf8(output.stdout).unwrap();
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some("    5月 2000          6月 2000          ")
    );
    assert_eq!(lines.next(), Some("月  1  8 15 22 29        5 12 19 26   "));
}

#[test]
fn easter() {
    check(NCAL, &["-Je", "2024"], "March 31 2024\n");
    for flags in ["-e", "-Je"] {
        assert_eq!(
            run(NCAL, "C", &[flags, "1500"]).stdout,
            run(NCAL, "C", &["-o", "1500"]).stdout
        );
    }
    check(NCAL, &["-e", "2024"], "March 31 2024\n");
    check(NCAL, &["-o", "2024"], "May  5 2024\n");
    check(NCAL, &["-Jo", "2024"], "April 22 2024\n");
}

#[test]
fn errors() {
    check_error(NCAL, &["0"], "ncal: year `0' not in range 1..9999\n");
    check_error(NCAL, &["13", "2000"], "ncal: 13 is neither a month number");
    check_error(NCAL, &["-s", "XX"], "ncal: XX: invalid country code\n");
    check_error(NCAL, &["-Z"], "illegal option -- Z\nUsage: cal");
    check_error(NCAL, &["-e", "4", "2000"], "Usage: cal");
    check_error(CAL, &["-w"], "Usage: cal");
    check_error(NCAL, &["-C", "-w"], "Usage: cal");
    check_error(NCAL, &["5x", "2000"], "ncal: 5x is neither a month number");
    check_error(NCAL, &["-3", "-y"], "ncal: -3 together with -y is not");
    check_error(NCAL, &["-A0"], "ncal: Argument to -A must be positive\n");
    check_error(NCAL, &["-B99999"], "ncal: months not in range");
    check_error(NCAL, &["-d", "2020"], "ncal: 2020: invalid month");
}

/// Compares against the original C programs, when `NCAL_REFERENCE_DIR` names a
/// directory with `ncal` and `cal` built from them (see README.md).
#[test]
#[ignore = "requires NCAL_REFERENCE_DIR with the C binaries"]
fn matches_reference() {
    let dir = std::env::var("NCAL_REFERENCE_DIR").expect("set NCAL_REFERENCE_DIR");
    let compare = |name: &str, locale: &str, args: &[&str]| {
        use std::os::unix::process::CommandExt;
        // getopt uses argv[0] in diagnostics. Give both executables the same name.
        let invoke = |path: &str| {
            Command::new(path)
                .arg0(name)
                .args(args)
                .env("LC_ALL", locale)
                .output()
                .unwrap()
        };
        let ours = invoke(if name == "cal" { CAL } else { NCAL });
        let theirs = invoke(&format!("{dir}/{name}"));
        let context = format!("LC_ALL={locale} {name} {args:?}");
        assert_eq!(ours.status, theirs.status, "{context}");
        assert_eq!(ours.stdout, theirs.stdout, "stdout {context}");
        assert_eq!(ours.stderr, theirs.stderr, "stderr {context}");
    };
    for args in [
        &["-Z"][..],
        &["-A"],
        &["-s", "XX"],
        &["-3", "-y"],
        &["13", "2024"],
        &["0"],
        &["-e", "2", "2024"],
    ] {
        compare("ncal", "C", args);
    }
    compare("cal", "C", &["-w"]);
    let available = Command::new("locale").arg("-a").output().unwrap();
    if available
        .stdout
        .split(|&b| b == b'\n')
        .any(|l| l == b"de_DE.ISO8859-1")
    {
        compare("ncal", "de_DE.ISO8859-1", &["3", "2024"]);
    }
    let years = (1..=9999).step_by(97).chain([
        4, 100, 1582, 1583, 1584, 1700, 1752, 1753, 1900, 1918, 1924, 2000, 9998, 9999,
    ]);
    for year in years {
        let year = year.to_string();
        for options in [
            "-y", "-j", "-w", "-jw", "-J", "-e", "-o", "-Jo", "-Je", "-sRU",
        ] {
            compare("ncal", "en_US.UTF-8", &[options, &year]);
        }
        for options in ["-y", "-j", "-A2", "-B2"] {
            compare("cal", "en_US.UTF-8", &[options, &year]);
        }
    }
    for locale in ["C", "de_DE.UTF-8", "fr_FR.UTF-8", "ru_RU.UTF-8"] {
        compare("ncal", locale, &["-p"]);
        for month in 1..=12 {
            let month = month.to_string();
            for name in ["ncal", "cal"] {
                compare(name, locale, &[&month, "1918"]);
                compare(name, locale, &["-j", &month, "1700"]);
                compare(name, locale, &["-3", &month, "2026"]);
            }
        }
    }
}

#[test]
fn calendar_boundaries() {
    let output = run(NCAL, "C", &["-Jw", "-A2", "12", "9999"]);
    let calendar = String::from_utf8(output.stdout).unwrap();
    let rows: Vec<_> = calendar.lines().skip(1).collect();
    for (column, count) in [(1, 31), (2, 29)] {
        let start = 2 + 18 * column;
        let mut days: Vec<u32> = rows[..7]
            .iter()
            .flat_map(|row| row[start..start + 18].split_whitespace())
            .map(|day| day.parse().unwrap())
            .collect();
        days.sort_unstable();
        assert_eq!(days, (1..=count).collect::<Vec<_>>());
    }
    assert!(rows[7].trim().is_empty());

    let output = run(NCAL, "C", &["-j", "-B10", "1", "1"]);
    let calendar = String::from_utf8(output.stdout).unwrap();
    assert!(calendar.lines().nth(1).unwrap().starts_with("Mo  61"));
    assert!(calendar.contains(" 366 "));
}

#[test]
fn highlight_dates_must_exist() {
    for date in [
        "2024-02-31",
        "2023-02-29",
        "2024-04-31",
        "1752-09-03",
        "1752-09-13",
    ] {
        check_error(NCAL, &["-H", date], "invalid date");
    }
    for date in ["2024-02-29", "1752-09-02", "1752-09-14", "1700-02-29"] {
        assert!(run(NCAL, "C", &["-H", date]).status.success(), "{date}");
    }
}

#[test]
fn numeric_inputs_do_not_wrap() {
    for n in [
        "4294967297",
        "-4294967295",
        "999999999999999999999",
        "-999999999999999999999",
    ] {
        for args in [
            vec!["-A", n],
            vec!["-B", n],
            vec!["--", n],
            vec!["--", n, "2024"],
        ] {
            assert_eq!(run(NCAL, "C", &args).status.code(), Some(64), "{args:?}");
        }
    }
    check_error(NCAL, &["-A2147483648"], "Argument to -A");
    check_error(NCAL, &["10000"], "year");
}

#[test]
fn explicit_year_relative_months() {
    for (month, expected) in [("3f", "March 2025"), ("3p", "March 2023")] {
        assert_eq!(titles(&[month, "2024"]), expected);
        assert_eq!(titles(&["-m", month, "2024"]), expected);
    }
    assert_eq!(titles(&["-m", "1f", "-d", "2024-12"]), "January 2025");
    assert_eq!(titles(&["-m", "12p", "-d", "2024-01"]), "December 2023");
}

#[cfg(target_vendor = "apple")]
#[test]
fn localized_titles_and_labels() {
    use std::collections::HashSet;
    use unicode_width::UnicodeWidthStr;
    for locale in [
        "ru_RU.UTF-8",
        "ja_JP.UTF-8",
        "cs_CZ.UTF-8",
        "mn_MN.UTF-8",
        "ga_IE.UTF-8",
        "ar_EG.UTF-8",
        "he_IL.UTF-8",
        "pt_BR.UTF-8",
        "hu_HU.UTF-8",
        "kk_KZ.UTF-8",
        "hy_AM.UTF-8",
    ] {
        for month in 1..=12 {
            let output = run(NCAL, locale, &[&month.to_string(), "2024"]);
            assert!(output.stderr.is_empty(), "{locale}");
            let calendar = std::str::from_utf8(&output.stdout).unwrap();
            let title = calendar
                .lines()
                .next()
                .unwrap()
                .trim()
                .strip_suffix(" 2024")
                .unwrap();
            assert_eq!(
                run(NCAL, locale, &[title, "2024"]).stdout,
                output.stdout,
                "{locale} {title}"
            );
        }
        for bin in [CAL, NCAL] {
            let output = run(bin, locale, &["-A1", "9", "2024"]);
            let text = String::from_utf8(output.stdout).unwrap();
            let mut lines = text.lines();
            let heading = lines.next().unwrap();
            assert!(
                heading.split_once("2024").unwrap().1.starts_with(' '),
                "{text}"
            );
            let width = heading.width() - if bin == NCAL { 2 } else { 0 };
            assert!(lines.clone().all(|line| line.width() == width), "{text}");
            if bin == NCAL {
                let labels: HashSet<_> = lines
                    .map(|line| line.trim_end_matches(|c: char| c == ' ' || c.is_ascii_digit()))
                    .collect();
                assert_eq!(labels.len(), 7, "{text}");
            }
        }
    }
}

#[cfg(target_vendor = "apple")]
#[test]
fn mixed_locale_preserves_utf8_weekdays() {
    for locale in ["ja_JP.UTF-8", "zh_CN.UTF-8", "ru_RU.UTF-8"] {
        let args = ["2", "2024"];
        let output = Command::new(CAL)
            .env_remove("LC_ALL")
            .env("LANG", "C")
            .env("LC_TIME", locale)
            .env("LC_CTYPE", "C")
            .args(args)
            .output()
            .unwrap();
        let expected = run(CAL, locale, &args);
        let header = |bytes: Vec<u8>| {
            String::from_utf8(bytes)
                .unwrap()
                .lines()
                .nth(1)
                .unwrap()
                .to_owned()
        };
        assert_eq!(header(output.stdout), header(expected.stdout), "{locale}");
    }
}

#[test]
fn option_order_and_layout_switches() {
    check_error(CAL, &["-wN"], "Usage:");
    check_error(NCAL, &["-Cw"], "Usage:");
    for (bin, flags, expected, args) in [
        (CAL, "-Nw", NCAL, "-w"),
        (NCAL, "-wC", CAL, "-C"),
        (NCAL, "-CN", NCAL, "-N"),
        (NCAL, "-JsGB", NCAL, "-sGB"),
    ] {
        let actual = run(bin, "C", &[flags, "3", "2024"]);
        assert!(actual.status.success(), "{flags}");
        assert_eq!(
            actual.stdout,
            run(expected, "C", &[args, "3", "2024"]).stdout
        );
    }
    assert_eq!(
        run(NCAL, "C", &["-sGB", "-J", "3", "2024"]).stdout,
        run(NCAL, "C", &["-J", "3", "2024"]).stdout
    );
    assert_eq!(
        run(NCAL, "C", &["-pZ"]).stdout,
        run(NCAL, "C", &["-p"]).stdout
    );
}

#[test]
fn reject_partial_arguments() {
    for args in [
        &["-d", "2024x02junk"][..],
        &["-d", "2024-02junk", "2024"],
        &["-H", "2024x02-12"],
        &["-H", "2024-02-12x"],
        &["-m", "5foo", "2024"],
        &["Mayhem", "2024"],
        &["2024x"],
        &["-A1x"],
        &["-B2x"],
    ] {
        assert_eq!(run(NCAL, "C", args).status.code(), Some(64), "{args:?}");
    }
    assert_eq!(titles(&["-d", "2020-2"]), "February 2020");
    assert_eq!(titles(&["Feb", "2020"]), "February 2020");
}

#[cfg(any(target_vendor = "apple", target_os = "linux"))]
#[test]
fn terminal_highlighting() {
    for bin in [NCAL, CAL] {
        let args = ["-H", "2024-02-15", "2", "2024"];
        let plain = String::from_utf8(run(bin, "C", &args).stdout).unwrap();
        assert!(!plain.contains(['\x1b', '\x08']));
        for disabled in [false, true] {
            // script(1) supplies a real terminal to the child.
            let mut command = Command::new("script");
            #[cfg(target_vendor = "apple")]
            command.args(["-q", "/dev/null", bin]);
            #[cfg(target_os = "linux")]
            command
                .args([
                    "-qec",
                    r#""$CAL_BIN" $CAL_FLAGS -H 2024-02-15 2 2024"#,
                    "/dev/null",
                ])
                .env("CAL_BIN", bin)
                .env("CAL_FLAGS", if disabled { "-h" } else { "" });
            #[cfg(target_vendor = "apple")]
            {
                if disabled {
                    command.arg("-h");
                }
                command.args(args);
            }
            let output = command
                .env("LC_ALL", "C")
                .env("TERM", "xterm")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            let captured = String::from_utf8(output.stdout)
                .unwrap()
                .replace("\r\n", "\n");
            // BSD script may echo the EOF sent to the child's stdin.
            let text = captured.strip_prefix("^D\x08\x08").unwrap_or(&captured);
            let expected = if disabled {
                plain.clone()
            } else {
                plain.replace("15", "\x1b[7m15\x1b[27m")
            };
            assert_eq!(text, expected);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires en_US.UTF-8 and de_DE.UTF-8"]
fn localized_easter_order() {
    for (locale, expected) in [
        ("en_US.UTF-8", "March 31 2024\n"),
        ("de_DE.UTF-8", "31 März 2024\n"),
    ] {
        let output = run(NCAL, locale, &["-e", "2024"]);
        assert!(output.status.success(), "{locale}");
        assert!(output.stderr.is_empty(), "{locale}");
        assert_eq!(output.stdout, expected.as_bytes());
    }
}
