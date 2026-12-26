# ncal review backlog

Review baseline: Rust commit `322858d` on macOS. Use `misc_cmds-45` as the
primary compatibility reference and `misc_cmds-32` from macOS 10.9 to check
historical behavior. Record intentional changes to upstream behavior in the
README and update the manual where user-visible semantics change.

## P1 — Terminal safety

- [x] **Remove the fixed-size capability buffer** in [terminal.rs](src/terminal.rs).
  The wrapper serializes ncurses lookups and copies each capability from
  ncurses-owned storage. Verified standout and overstrike output for both
  binaries in a macOS pseudo-terminal with xterm, dumb, unknown, and unset
  `TERM` values.

## P2 — Calendar and date correctness

- [x] Keep Julian mode active through December 99999. Regression coverage
  includes January and February 10000 and blank Julian week numbers.
- [x] Use Euclidean division for year-zero ordinals. March 1 is day 61
  and December 31 is day 366.
- [x] Reject nonexistent highlight dates by round-tripping them through
  the British calendar, including the September 1752 reform gap.

## P2 — Command-line behavior

- [x] Validate counts, months, and years before narrowing to 32 bits.
- [x] Use the adjacent year for both positional and `-m` relative months
  with an explicit year. Keep current-month comparisons for omitted years.

## P2 — Internationalization

- [x] Recognize printed standalone month names, including numeric-leading
  names. All 996 month titles round-tripped across 83 macOS UTF-8 locales.
- [x] Expand ambiguous weekday labels. All 83 locales had seven distinct labels.
- [x] Preserve UTF-8 character boundaries with mixed locale categories.
- [x] Expand columns to fit localized headings and weekday labels in both layouts.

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
