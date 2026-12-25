//! A Rust port of the BSD `ncal(1)` / `cal(1)` utilities.
//!
//! Derived from the FreeBSD sources, Copyright (c) 1997 Wolfgang Helbig;
//! see LICENSE-BSD.
//!
//! * [`calendar`] and [`easter`] are pure date arithmetic (C: libcalendar).
//! * [`reform`] knows when each country left the Julian calendar.
//! * [`render`] lays out months and years.
//! * [`locale`] is the only module that talks to the C library.
//! * [`cli`] parses arguments and ties everything together.

pub mod calendar;
pub mod cli;
pub mod easter;
pub mod locale;
pub mod reform;
pub mod render;
