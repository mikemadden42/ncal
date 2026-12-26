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

- [x] Validate complete arguments, including month names, numeric suffixes,
  and debug dates. Keep single-digit months for `-d`.
- [x] Document Western and Orthodox Easter and the pre-1583 rule.
- [x] Use locale date order on Linux and test US and German dates in native CI.

## P3 — Library and maintainability

- [x] Keep locale, terminal, and rendering internals private. Initialize the
  process locale once and serialize terminal lookups.
- [x] Add checked date construction and reform-aware validation. Document
  CLI, display, and arithmetic bounds.
- [x] Separate option parsing, request validation, and execution. Cover
  order-sensitive options and layout switches.

## P3 — Regression tests and reference comparisons

- [x] Mark the optional C comparison ignored and document explicit invocation.
- [x] Compare raw output bytes, including a Latin-1 locale when available.
- [x] Compare stderr and exit status with a common executable name.
- [x] Exercise all country reforms, ISO week boundaries, and Easter invariants.
- [x] Verify terminal highlighting, disabled highlighting, and redirected
  output in both layouts.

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
NCAL_REFERENCE_DIR="$PWD/target/reference" cargo test --release --offline --test cli matches_reference -- --ignored
cargo clippy --offline --all-targets -- -D warnings
```
