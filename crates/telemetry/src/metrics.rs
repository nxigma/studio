//! Lightweight parser for Prometheus text exposition format (`/metrics`).

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MetricPoint {
    pub name: String,
    pub metric_type: String,
    pub help: String,
    pub labels: Vec<(String, String)>,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceMetrics {
    pub service: String,
    pub timestamp_ms: u64,
    pub points: Vec<MetricPoint>,
}

/// Parses Prometheus text exposition lines into flat `MetricPoint` entries.
pub fn parse_prometheus(body: &str) -> Vec<MetricPoint> {
    let mut help_map = std::collections::HashMap::<&str, &str>::new();
    let mut type_map = std::collections::HashMap::<&str, &str>::new();
    let mut points = Vec::new();

    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("# HELP ") {
            if let Some((name, help)) = rest.split_once(' ') {
                help_map.insert(name.trim(), help.trim());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("# TYPE ") {
            if let Some((name, ty)) = rest.split_once(' ') {
                type_map.insert(name.trim(), ty.trim());
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }

        if let Some((metric_part, val_part)) = split_metric_and_value(line)
            && let Ok(value) = val_part.parse::<f64>()
        {
            let (name, labels) = parse_name_and_labels(metric_part);
            // Histograms emit `_bucket`, `_sum`, `_count` suffixes; look up base family type too.
            let base = name
                .strip_suffix("_bucket")
                .or_else(|| name.strip_suffix("_sum"))
                .or_else(|| name.strip_suffix("_count"))
                .unwrap_or(name);
            let metric_type = type_map.get(name).or_else(|| type_map.get(base)).copied().unwrap_or("untyped");
            let help = help_map.get(name).or_else(|| help_map.get(base)).copied().unwrap_or("");
            points.push(MetricPoint {
                name: name.to_owned(),
                metric_type: metric_type.to_owned(),
                help: help.to_owned(),
                labels,
                value,
            });
        }
    }
    points
}

fn split_metric_and_value(line: &str) -> Option<(&str, &str)> {
    // Labels may contain spaces inside quotes, so find the last whitespace outside `{...}`.
    let start_search = line.rfind('}').map(|i| i + 1).unwrap_or(0);
    let tail = &line[start_search..];
    let ws = tail.find(char::is_whitespace)?;
    let metric = line[..start_search + ws].trim();
    let rest = line[start_search + ws..].trim();
    let val = rest.split_whitespace().next()?;
    Some((metric, val))
}

fn parse_name_and_labels(s: &str) -> (&str, Vec<(String, String)>) {
    let Some(open) = s.find('{') else {
        return (s.trim(), Vec::new());
    };
    let name = s[..open].trim();
    let inner = s[open + 1..].trim_end_matches('}').trim();
    if inner.is_empty() {
        return (name, Vec::new());
    }
    let mut labels = Vec::new();
    for pair in inner.split(',') {
        if let Some((k, v)) = pair.split_once('=') {
            let k = k.trim();
            let v = v.trim().trim_matches('"');
            if !k.is_empty() {
                labels.push((k.to_owned(), v.to_owned()));
            }
        }
    }
    (name, labels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prometheus_text_families() {
        let sample = "\
# HELP http_requests_total Total HTTP requests
# TYPE http_requests_total counter
http_requests_total{method=\"GET\",status=\"200\"} 7
http_requests_in_flight 1
# TYPE http_request_duration_seconds histogram
http_request_duration_seconds_bucket{le=\"0.005\"} 6
";
        let pts = parse_prometheus(sample);
        assert_eq!(pts.len(), 3);
        assert_eq!(pts[0].name, "http_requests_total");
        assert_eq!(pts[0].metric_type, "counter");
        assert_eq!(pts[0].labels, vec![("method".into(), "GET".into()), ("status".into(), "200".into())]);
        assert_eq!(pts[0].value, 7.0);
        assert_eq!(pts[1].name, "http_requests_in_flight");
        assert_eq!(pts[1].value, 1.0);
        assert_eq!(pts[2].metric_type, "histogram");
    }
}
