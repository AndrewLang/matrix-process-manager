pub fn bytes_precise(value: u64) -> String {
    let value_f = value as f64;
    if value >= 1 << 30 {
        format!("{:.2} GB", value_f / (1u64 << 30) as f64)
    } else if value >= 1 << 20 {
        format!("{:.1} MB", value_f / (1u64 << 20) as f64)
    } else if value >= 1 << 10 {
        format!("{:.1} KB", value_f / 1024.)
    } else {
        format!("{value} B")
    }
}

pub fn bytes_compact(value: u64) -> String {
    let value_f = value as f64;
    if value >= 1 << 40 {
        format!("{:.1} TB", value_f / (1u64 << 40) as f64)
    } else if value >= 1 << 30 {
        format!("{:.1} GB", value_f / (1u64 << 30) as f64)
    } else if value >= 1 << 20 {
        format!("{:.1} MB", value_f / (1u64 << 20) as f64)
    } else if value >= 1 << 10 {
        format!("{:.0} KB", value_f / 1024.)
    } else {
        format!("{value} B")
    }
}

pub fn bytes_rate(value: u64) -> String {
    format!("{}/s", bytes_precise(value))
}

pub fn megahertz(value: u64) -> String {
    if value == 0 {
        "Unavailable".into()
    } else {
        format!("{:.2} GHz", value as f64 / 1000.)
    }
}

pub fn duration(total_seconds: u64) -> String {
    format!(
        "{}:{:02}:{:02}:{:02}",
        total_seconds / 86400,
        total_seconds % 86400 / 3600,
        total_seconds % 3600 / 60,
        total_seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_match_the_original_interface() {
        assert_eq!(bytes_precise(1_610_612_736), "1.50 GB");
        assert_eq!(bytes_compact(1_610_612_736), "1.5 GB");
        assert_eq!(bytes_precise(1536), "1.5 KB");
        assert_eq!(duration(90_061), "1:01:01:01");
    }
}
