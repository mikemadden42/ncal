# ncal

A Rust port of the BSD `cal(1)` and `ncal(1)` calendar utilities, based on the
sources in macOS 26 (`misc_cmds-45`), which come from FreeBSD.

```
$ ncal -w 9 1752
    September 1752
Mo    18 25
Tu  1 19 26
We  2 20 27
Th 14 21 28
Fr 15 22 29
Sa 16 23 30
Su 17 24
      38 39
```

`cargo install --path .` installs both `ncal` and `cal`. They are the same
program, which behaves like `cal` if its name starts with that. See
`man/ncal.1` for the options.

The only system library needed beyond libc is ncurses, for highlighting. It is part of macOS; on
Linux, install its development package (such as `libncurses-dev`).

## Layout

| File              | Contents                                    | C original         |
| ----------------- | ------------------------------------------- | ------------------ |
| `src/calendar.rs` | dates, day numbers, weekdays and weeks      | `calendar.c`       |
| `src/easter.rs`   | dates of Easter                             | `easter.c`         |
| `src/reform.rs`   | switches from Julian to Gregorian calendar  | `ncal.c`           |
| `src/render.rs`   | layout of months and years                  | `ncal.c`           |
| `src/locale.rs`   | safe wrappers for the C library             | `ncal.c`           |
| `src/terminal.rs` | highlighting, with a wrapper for termcap    | `ncal.c`           |
| `src/cli.rs`      | command line                                | `ncal.c`, `getopt` |

## Testing

`cargo test` runs the self-contained tests. To also compare the output with that
of the original, build it and point the tests to it:

```
mkdir -p target/reference
cc -w -I$SRC -o target/reference/ncal $SRC/*.c -lncurses   # SRC=.../misc_cmds/ncal
cp target/reference/ncal target/reference/cal
NCAL_REFERENCE_DIR=$PWD/target/reference cargo test --release --test cli matches_reference -- --ignored
```

Terminal tests use `script(1)` (from util-linux on Linux). On Linux with
`en_US.UTF-8` and `de_DE.UTF-8` installed, verify Easter ordering with
`cargo test --test cli localized_easter_order -- --ignored`.

## Library

The public library exposes calendar arithmetic, Easter, country reforms, and
the CLI entry point. Rendering, terminal access, and locale management are
internal. Use `Date::try_new` to check field ranges and `Reform::checked_day`
to verify a civil date under the selected calendar. Explicit CLI years span
1–9999. Surrounding months span March 0 through December 99999. Arithmetic
also accepts year 100000 for end-of-range calculations.

## Compatibility

The output is meant to be identical to that of the original, with these
deliberate exceptions:

- `ncal -C` and `ncal -H` obey the calendar switch of 1752, just like `cal`. The
  original forgets about it unless invoked as `cal`.
- Names are aligned by their width on the terminal. The original counts
  characters, which misaligns columns in Chinese and Japanese, for example.
- Long month names and combining characters are shown in full. The original cuts
  off vowel signs in Hindi, and repeats or fails on some Irish and Mongolian
  month names.
- Malformed dates for `-d` and `-H`, and months before March of year 0 or after
  year 99999 (with `-A` and `-B`), are errors rather than undefined behavior.
- `-J` stays Julian throughout the display range, including year 10000.
  Day-of-year numbering accounts for the Julian leap day in year zero.
- `-H` rejects nonexistent dates, including September 3–13, 1752.
- Numeric arguments and localized month names must be consumed in full.
  Relative months accept one suffix letter. Debug dates require hyphens and
  four-digit years. `-d` accepts one or two month digits.
- Out-of-range numeric arguments are checked before conversion to 32 bits.
- With an explicit year, `-m 3f 2024` and `3f 2024` both select March 2025.
  The suffix `p` selects the previous year. Without a year, both suffixes
  are relative to the current month.
- Printed standalone month names are accepted as input. Ambiguous weekday
  labels expand to longer names, and columns widen to fit long titles.
  UTF-8 labels use `unicode-width` even when `LC_CTYPE` differs from `LC_TIME`.
- A repeated `-B` is reported as such, not as a repeated `-A`.

## License

MIT for the port (`LICENSE`); the original's BSD license (`LICENSE-BSD`)
applies as well.
