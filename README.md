# ncal

A Rust port of the BSD `cal(1)` and `ncal(1)` calendar utilities, based on the
sources in Mac OS X 10.9 (`misc_cmds-32`), which come from FreeBSD.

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
program, which behaves like `cal` if invoked by that name. See `man/ncal.1` for
the options.

## Layout

| File              | Contents                                    | C original         |
| ----------------- | ------------------------------------------- | ------------------ |
| `src/calendar.rs` | dates, day numbers, weekdays and weeks      | `calendar.c`       |
| `src/easter.rs`   | dates of Easter                             | `easter.c`         |
| `src/reform.rs`   | switches from Julian to Gregorian calendar  | `ncal.c`           |
| `src/render.rs`   | layout of months and years                  | `ncal.c`           |
| `src/locale.rs`   | safe wrappers for the C library (all `unsafe` code) | `ncal.c`   |
| `src/cli.rs`      | command line                                | `ncal.c`, `getopt` |

## Testing

`cargo test` runs the self-contained tests. To also compare the output with that
of the original, build it and point the tests to it:

```
mkdir -p target/reference
cc -w -I$SRC -o target/reference/ncal $SRC/*.c   # SRC=.../misc_cmds-32/ncal
cp target/reference/ncal target/reference/cal
NCAL_REFERENCE_DIR=$PWD/target/reference cargo test --release
```

## Compatibility

The output is meant to be identical to that of the original, quirks included.
For example, `cal -m 8 1999` shows all of 1999, although the manual says
otherwise.

The exception is locales whose month names overflow the original's fixed-size
buffers (such as `mn_MN`), or don't match their declared encoding
(`zh_HK.Big5HKSCS`). There the original crashes or prints garbage; this port
doesn't.

## License

MIT for the port (`LICENSE`); the original's BSD license (`LICENSE-BSD`)
applies as well.
