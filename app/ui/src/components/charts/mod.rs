//! Charts as inline SVG. They follow the width of their container, take their colours from the
//! style sheet (`.chart-*` in `styles/dashboard.css`) and compute their geometry in pure
//! functions. The drawing itself is hidden from screen readers: every chart has names for its
//! data points, which the keyboard reaches, and the same numbers as a table or a list.

mod axis;
pub mod balance;
pub mod cash_flow;
pub mod donut;
mod geometry;
mod points;
mod width;
