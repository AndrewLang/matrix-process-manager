use gaf::Signal;
use std::cmp::Ordering;

/// The column widths and sort order of a System theme table, kept while the
/// app runs.
#[derive(Default)]
pub struct TableState {
    /// Every column's width once one is dragged; empty until then.
    pub widths: Signal<Vec<f32>>,
    /// The sorted column and whether it is descending.
    pub sort: Signal<Option<(usize, bool)>>,
}

impl TableState {
    /// Cycles `column` through ascending, descending and unsorted.
    pub fn toggle_sort(&self, column: usize) {
        self.sort.set(next_sort(self.sort.get(), column));
    }

    /// Sorts `items` by the sorted column's values, keeping their order when
    /// unsorted.
    pub fn sort_by<T>(&self, items: &mut [T], value: impl Fn(&T, usize) -> String) {
        let Some((column, descending)) = self.sort.get() else {
            return;
        };
        items.sort_by(|a, b| {
            let order = compare(&value(a, column), &value(b, column));
            if descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}

/// The sort after clicking `column`'s header: ascending, descending, then
/// unsorted.
pub fn next_sort(sort: Option<(usize, bool)>, column: usize) -> Option<(usize, bool)> {
    match sort {
        Some((current, false)) if current == column => Some((column, true)),
        Some((current, true)) if current == column => None,
        _ => Some((column, false)),
    }
}

/// Compares numbers with size or age units, such as `1.2GB` and `3 days ago`,
/// by amount, before other text, which is compared ignoring case.
pub fn compare(a: &str, b: &str) -> Ordering {
    match (amount(a), amount(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// The value of a number with an optional unit, as Docker writes them.
fn amount(text: &str) -> Option<f64> {
    let text = text.trim();
    let (number, rest) = if let Some(rest) = text.strip_prefix("Less than a ") {
        (0.5, rest)
    } else if let Some(rest) = text
        .strip_prefix("About a ")
        .or_else(|| text.strip_prefix("About an "))
    {
        (1., rest)
    } else {
        let end = text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len());
        (text[..end].parse().ok()?, &text[end..])
    };
    let unit = rest.split_whitespace().next().unwrap_or_default();
    let scale = match unit.trim_end_matches('s') {
        "" | "%" | "B" | "second" => 1.,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        "minute" => 60.,
        "hour" => 3600.,
        "day" => 86_400.,
        "week" => 604_800.,
        "month" => 2_592_000.,
        "year" => 31_536_000.,
        _ => return None,
    };
    Some(number * scale)
}

#[cfg(test)]
mod tests {
    use super::compare;

    #[test]
    fn compares_docker_sizes_and_ages_by_amount() {
        let mut values = ["1.2GB", "850MB", "12.3kB", "nginx", "3 days ago"];
        values.sort_by(|a, b| compare(a, b));
        assert_eq!(
            values,
            ["12.3kB", "3 days ago", "850MB", "1.2GB", "nginx"]
        );
        let mut ages = [
            "2 weeks ago",
            "About an hour ago",
            "3 days ago",
            "Less than a second ago",
        ];
        ages.sort_by(|a, b| compare(a, b));
        assert_eq!(
            ages,
            [
                "Less than a second ago",
                "About an hour ago",
                "3 days ago",
                "2 weeks ago",
            ]
        );
    }
}
