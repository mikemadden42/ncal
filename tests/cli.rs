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
            "    September 1752\n",
            "Mo    18 25\n",
            "Tu  1 19 26\n",
            "We  2 20 27\n",
            "Th 14 21 28\n",
            "Fr 15 22 29\n",
            "Sa 16 23 30\n",
            "Su 17 24\n",
            "      38 39\n",
        ),
    );
}

#[test]
fn cal_month() {
    check(
        CAL,
        &["feb", "2024"],
        concat!(
            "   February 2024\n",
            "Su Mo Tu We Th Fr Sa\n",
            "             1  2  3\n",
            " 4  5  6  7  8  9 10\n",
            "11 12 13 14 15 16 17\n",
            "18 19 20 21 22 23 24\n",
            "25 26 27 28 29\n",
            "\n",
        ),
    );
}

#[test]
fn cal_day_of_year() {
    check(
        CAL,
        &["-j", "12", "2024"],
        concat!(
            "       December 2024\n",
            " Su  Mo  Tu  We  Th  Fr  Sa\n",
            "336 337 338 339 340 341 342\n",
            "343 344 345 346 347 348 349\n",
            "350 351 352 353 354 355 356\n",
            "357 358 359 360 361 362 363\n",
            "364 365 366\n",
            "\n",
        ),
    );
}

#[test]
fn easter() {
    check(NCAL, &["-e", "2024"], "March 31 2024\n");
    check(NCAL, &["-o", "2024"], "May  5 2024\n");
    check(NCAL, &["-Jo", "2024"], "April 22 2024\n");
}

#[test]
fn errors() {
    check_error(NCAL, &["0"], "ncal: year 0 not in range 1..9999\n");
    check_error(NCAL, &["13", "2000"], "ncal: 13 is neither a month number");
    check_error(NCAL, &["-s", "XX"], "ncal: XX: invalid country code\n");
    check_error(NCAL, &["-Z"], "illegal option -- Z\nusage: cal");
    check_error(NCAL, &["-e", "4", "2000"], "usage: cal");
    check_error(CAL, &["-w"], "usage: cal");
}

/// Compares against the original C programs, when `NCAL_REFERENCE_DIR` names a
/// directory with `ncal` and `cal` built from them (see README.md).
#[test]
fn matches_reference() {
    let Ok(dir) = std::env::var("NCAL_REFERENCE_DIR") else {
        eprintln!("NCAL_REFERENCE_DIR not set, skipping");
        return;
    };
    let compare = |name: &str, locale: &str, args: &[&str]| {
        let ours = run(if name == "cal" { CAL } else { NCAL }, locale, args);
        let theirs = run(&format!("{dir}/{name}"), locale, args);
        let context = format!("LC_ALL={locale} {name} {args:?}");
        assert_eq!(
            String::from_utf8_lossy(&ours.stdout),
            String::from_utf8_lossy(&theirs.stdout),
            "{context}"
        );
        assert_eq!(ours.status.code(), theirs.status.code(), "{context}");
    };

    let years = (1..=9999).step_by(97).chain([
        4, 100, 1582, 1583, 1584, 1700, 1752, 1753, 1900, 1918, 1924, 2000, 9998, 9999,
    ]);
    for year in years {
        let year = year.to_string();
        for options in [
            "-y", "-j", "-w", "-jw", "-J", "-e", "-o", "-Jo", "-Je", "-sLN",
        ] {
            compare("ncal", "en_US.UTF-8", &[options, &year]);
        }
        for options in ["-y", "-j"] {
            compare("cal", "en_US.UTF-8", &[options, &year]);
        }
    }
    for locale in ["C", "de_DE.UTF-8", "ja_JP.UTF-8", "ru_RU.UTF-8"] {
        compare("ncal", locale, &["-p"]);
        for month in 1..=12 {
            let month = month.to_string();
            for name in ["ncal", "cal"] {
                compare(name, locale, &[&month, "1918"]);
                compare(name, locale, &["-j", &month, "1700"]);
            }
        }
    }
}
