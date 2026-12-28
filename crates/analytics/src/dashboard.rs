//! What the dashboard shows beyond the plain analysis.

mod donut;
mod income;
mod period;
mod series_list;

pub use donut::{DONUT_SLICES, DonutSlice, donut_slices, spending_rows};
pub use income::{DisplayedIncome, SALARY_CATEGORY_ID, displayed_income};
pub use period::{DateRange, Period, months_with_data, years_with_data};
pub use series_list::{
    ManualSeries, SeriesCandidate, SeriesOverride, SeriesOverrides, display_label, hidden_series,
    listed_series, manual_series_candidates,
};
