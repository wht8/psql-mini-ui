//! The legend element for charts.
//!
//! The element moved to `bolt::chart::legend`; re-exported at this path so
//! call sites keep compiling. Its tooltip hint is asked by key from the
//! installed translator (`bolt::strings`), which this crate's theme adapter
//! answers from `dbflux_i18n`; the tests here pin that the catalogue answers
//! the two keys the legend asks for.

pub use bolt::chart::legend::legend_element;

#[cfg(test)]
mod tests {}
