//! A Rust port of the BSD `ncal(1)` / `cal(1)` utilities.
//!
//! Derived from the FreeBSD sources, Copyright (c) 1997 Wolfgang Helbig;
//! see LICENSE-BSD.
//!
//! * [`calendar`] and [`easter`] are pure date arithmetic (C: libcalendar).
//! * [`reform`] knows when each country left the Julian calendar.
//! * [`cli::main`] is the process entry point. It adopts the environment
//!   locale at startup. Keep locale and terminal operations inside the CLI.

pub mod calendar;
pub mod cli;
pub mod easter;
mod locale;
pub mod reform;
mod render;
mod terminal;
