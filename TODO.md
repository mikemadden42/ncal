# ncal review backlog

Review baseline: Rust commit `322858d` on macOS. Use `misc_cmds-45` as the
primary compatibility reference and `misc_cmds-32` from macOS 10.9 to check
historical behavior. Record intentional changes to upstream behavior in the
README and update the manual where user-visible semantics change.

## P1 — Terminal safety

- [ ] **Remove the fixed-size capability buffer** in [terminal.rs](src/terminal.rs).
  Two calls to `tgetstr` write into a shared 512-byte area without a capacity
  argument. The safety comment covers lifetime but gives no bound on writes.
  Verify support for a null area on the supported ncurses versions, copy each
  returned capability immediately, and document the ownership guarantees.
  Exercise standout and overstrike output in a pseudo-terminal, including
  missing and unknown `TERM`. This was a static finding.

## P2 — Calendar and date correctness

- [ ] **Keep Julian mode active throughout the display range** in
  [reform.rs](src/reform.rs). `ncal -J -A2 12 9999` shows only January 1
  and an empty February in year 10000. The newer C reference does this too.
  Replace the reachable `Reform::NEVER` cutoff with an explicit permanent
  Julian mode or a day-number sentinel beyond the supported range. Verify
  January has 31 days, February has 29, and `-w` stays blank for Julian weeks.
- [ ] **Correct year-zero ordinal dates** in [calendar.rs](src/calendar.rs).
  `ncal -j -B10 1 1` shows March 1 as day 60 and December 31 as day 365.
  January and February use internal year -1. Use Euclidean division for
  Julian leap years and verify ordinals 61 and 366. Extend round-trip tests
  down to March 1 of year zero.
- [ ] **Reject nonexistent highlight dates** in [cli.rs](src/cli.rs).
  On a terminal, `ncal -H 2024-02-31 3 2024` highlights March 2 and
  `ncal -H 1752-09-10 8 1752` highlights August 30. Round-trip the input
  through the British reform used for highlighting. Check leap days, short
  months, and September 2, 3, 13, and 14 of 1752. Reject invalid dates with
  exit status 64 even when stdout is redirected.

## P2 — Command-line behavior

- [ ] **Validate numbers before narrowing** in [cli.rs](src/cli.rs).
  `ncal -A4294967297 5 2024` treats the count as 1. Check the parsed
  `i64` before converting to `i32` for counts, months, and years. Test
  both signs, values just outside each allowed range, and saturated input.
  Document the departure from C integer truncation.
- [ ] **Resolve relative-month semantics with explicit years** in
  [cli.rs](src/cli.rs). `ncal -m 3f 2024` selects March 2024 while
  `ncal 3f 2024` selects March 2025. The newer C version also uses different
  reference months for these forms. Decide whether to preserve that behavior,
  document the choice, and test both forms with `f` and `p`, including
  year boundaries and a controlled current month via `-d`.

## P2 — Internationalization

- [ ] **Accept the month names printed by the renderer** in
  [locale.rs](src/locale.rs) and [cli.rs](src/cli.rs). Of 996 titles from
  83 installed UTF-8 locales, 184 were rejected across 21 locales. None
  selected a different month silently. Test standalone names (`%OB`),
  date forms (`%B`), abbreviations (`%b`), capitalization, and names
  starting with digits. Examples include `Январь` in Russian, `Únor` in
  Czech, and `1月` in Japanese. The older C version accepts `1月`.
  Round-trip all 12 displayed names in each available test locale.
- [ ] **Distinguish weekday labels** in [locale.rs](src/locale.rs).
  Taking the first two characters produced duplicate labels in 12 locales.
  `LC_ALL=ar_EG.UTF-8 cal 2 2024` prints the same label seven times.
  Check Arabic, Hebrew, Portuguese, Hungarian, Kazakh, and Armenian.
  Detect collisions, choose distinguishable labels, and account for their
  terminal widths in both layouts.
- [ ] **Preserve character boundaries with mixed locale categories** in
  [locale.rs](src/locale.rs). Reproduce with
  `env -u LC_ALL LANG=C LC_TIME=ja_JP.UTF-8 LC_CTYPE=C cal 2 2024`.
  Sunday was truncated to bytes `e6 97` instead of `e6 97 a5`. Verify
  complete characters and alignment for Japanese, Chinese, and Russian.
  The newer C version also emitted incomplete sequences.
- [ ] **Size columns to fit localized headings** in [render.rs](src/render.rs).
  `LC_ALL=ga_IE.UTF-8 ncal -A1 9 2024` joins adjacent titles without a gap.
  Also test `LC_ALL=mn_MN.UTF-8 ncal -A1 11 2024`. Compute column widths
  from headings, labels, and day cells. Apply the same widths across the
  row, including week numbers, while preserving existing spacing for titles
  that fit.

## P3 — Parsing, documentation, and portability

- [ ] **Check complete arguments** in [cli.rs](src/cli.rs) and
  [locale.rs](src/locale.rs). `ncal -d 2024x02junk`, `ncal -m 5foo 2024`,
  and `ncal Mayhem 2024` currently succeed. Validate date separators and
  trailing text. Preserve the tested single-digit month form `2020-2`.
  Decide how strictly to match C for numeric suffixes and partial
  `strptime` matches. Test the chosen behavior explicitly.
- [ ] **Correct the Easter options in [ncal.1](man/ncal.1)**. All three
  implementations show March 31 for both `-e 2024` and `-Je 2024`.
  `-o 2024` shows May 5 and `-Jo 2024` shows April 22. Explain how
  Julian output interacts with Orthodox Easter and the pre-1583 rule.
- [ ] **Respect local Easter date order on Linux** in [locale.rs](src/locale.rs).
  The fallback for platforms without BSD's `D_MD_ORDER` always chooses
  month-first output. Verify day-first and month-first locales on Linux.
  The review covered this path by source inspection only.

## P3 — Library and maintainability

- [ ] **Define the supported public API** in [lib.rs](src/lib.rs). Review
  whether locale initialization and terminal database access should be
  public. Account for concurrent callers and the lifetime of process-global
  C state. Keep implementation details private where possible.
- [ ] **Define and enforce date domains** in [calendar.rs](src/calendar.rs),
  [reform.rs](src/reform.rs), and [cli.rs](src/cli.rs). Explicit years span
  1–9999, while surrounding months span March 0–December 99999.
  `Date::new` permits month 13, which can panic during conversion.
  Provide checked construction or document and enforce preconditions at
  public entry points.
- [ ] **Separate option parsing, request validation, and execution** in
  [cli.rs](src/cli.rs). Cover order-sensitive options and layout switches
  with tests before restructuring `run`.

## P3 — Regression tests and reference comparisons

- [ ] Make the optional C comparison visibly skipped when
  `NCAL_REFERENCE_DIR` is absent. The current early return counts as a pass.
- [ ] Compare stdout as raw bytes in [tests/cli.rs](tests/cli.rs). Reserve
  lossy decoding for failure diagnostics. Include non-UTF-8 locales when
  available.
- [ ] Compare stderr and exit status for invalid options, missing arguments,
  bad values, and usage errors. Account for executable paths and documented
  diagnostic differences.
- [ ] Retain automated coverage of all 34 country reforms, ISO week boundaries,
  and Easter range and weekday invariants. Add the regression cases above
  alongside their fixes.
- [ ] Exercise actual terminal output with highlighting enabled, disabled,
  and redirected. Check cell alignment in both layouts.

## Review baseline and verification

The debug suite and release suite passed on macOS. The release run used
the newer C reference. Clippy passed with warnings denied. The older C
reference differed on annual spacing and blank lines. Its country table
also uses SW and LI, includes LN, and has a different Bulgarian reform date.

Additional one-off checks passed for Gregorian round-trips and Thursday-based
ISO week calculations on every day from 1583 through 99999, 801 days around
each of 34 reforms, and Western Easter's Sunday and March 22–April 25 bounds
from 1583 through 9999. The Easter checks did not independently verify every
exact date.

Use the [README](README.md#testing) to build the newer C reference, then run

```sh
cargo test --offline
NCAL_REFERENCE_DIR="$PWD/target/reference" cargo test --release --offline
cargo clippy --offline --all-targets -- -D warnings
```
