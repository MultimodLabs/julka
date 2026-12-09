use serde_json::Value;

use crate::agent::{AgentEvent, QuotaPeriod, QuotaStatus, QuotaWindow};

pub(super) fn quota(rate_limit: &Value) -> Vec<AgentEvent> {
    let mut windows = detailed_windows(&rate_limit["unifiedWindows"]);
    if let Some(main) = main_quota_window(rate_limit)
        && !windows.iter().any(|window| window.period == main.period)
    {
        windows.push(main);
    }
    if windows.is_empty() {
        return vec![];
    }
    vec![AgentEvent::Quota { windows }]
}

fn detailed_windows(windows: &Value) -> Vec<QuotaWindow> {
    windows
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, window)| quota_window(name, window))
        .collect()
}

fn main_quota_window(rate_limit: &Value) -> Option<QuotaWindow> {
    quota_window(rate_limit["rateLimitType"].as_str()?, rate_limit)
}

fn quota_window(name: &str, window: &Value) -> Option<QuotaWindow> {
    Some(QuotaWindow {
        period: quota_period(name),
        used_fraction: window["utilization"].as_f64(),
        resets_at_epoch_seconds: epoch_seconds(&window["resetsAt"])?,
        status: quota_status(window["status"].as_str()),
    })
}

fn epoch_seconds(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|seconds| seconds as i64))
}

fn quota_period(name: &str) -> QuotaPeriod {
    match name {
        "five_hour" => QuotaPeriod::FiveHours,
        "seven_day" => QuotaPeriod::SevenDays,
        other => QuotaPeriod::Other {
            detail: other.to_owned(),
        },
    }
}

fn quota_status(status: Option<&str>) -> QuotaStatus {
    match status {
        Some("allowed") => QuotaStatus::Allowed,
        Some("allowed_warning") => QuotaStatus::NearLimit,
        Some("rejected") => QuotaStatus::Exhausted,
        _ => QuotaStatus::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::{AgentEvent, QuotaPeriod, QuotaStatus, QuotaWindow};
    use crate::providers::claude::ClaudeStreamDecoder;

    fn rate_limit_line(windows: &str) -> String {
        format!(r#"{{"type":"rate_limit_event","rate_limit_info":{{"unifiedWindows":{windows}}}}}"#)
    }

    fn window(period: QuotaPeriod, used_fraction: f64, status: QuotaStatus) -> QuotaWindow {
        QuotaWindow {
            period,
            used_fraction: Some(used_fraction),
            resets_at_epoch_seconds: 1796729400,
            status,
        }
    }

    #[test]
    fn rate_limit_gives_every_quota_window() {
        let line = rate_limit_line(
            r#"{"five_hour":{"utilization":0.04,"resetsAt":1796729400,"status":"allowed"},
                "seven_day":{"utilization":0.47,"resetsAt":1796729400,"status":"allowed"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![
                    window(QuotaPeriod::FiveHours, 0.04, QuotaStatus::Allowed),
                    window(QuotaPeriod::SevenDays, 0.47, QuotaStatus::Allowed),
                ]
            }])
        );
    }

    #[test]
    fn warning_status_means_the_quota_is_near_its_limit() {
        let line = rate_limit_line(
            r#"{"five_hour":{"utilization":0.9,"resetsAt":1796729400,"status":"allowed_warning"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::FiveHours, 0.9, QuotaStatus::NearLimit)]
            }])
        );
    }

    #[test]
    fn rejected_status_means_the_quota_is_exhausted() {
        let line = rate_limit_line(
            r#"{"five_hour":{"utilization":1.0,"resetsAt":1796729400,"status":"rejected"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::FiveHours, 1.0, QuotaStatus::Exhausted)]
            }])
        );
    }

    #[test]
    fn unknown_quota_period_keeps_its_name() {
        let line = rate_limit_line(
            r#"{"seven_day_opus":{"utilization":0.2,"resetsAt":1796729400,"status":"allowed"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(
                    QuotaPeriod::Other {
                        detail: "seven_day_opus".into()
                    },
                    0.2,
                    QuotaStatus::Allowed
                )]
            }])
        );
    }

    #[test]
    fn quota_window_without_reset_time_is_skipped() {
        let line = rate_limit_line(r#"{"five_hour":{"utilization":0.2,"status":"allowed"}}"#);
        assert_eq!(ClaudeStreamDecoder.decode(&line), Ok(vec![]));
    }

    #[test]
    fn quota_window_without_status_is_kept_with_an_unknown_status() {
        let line = rate_limit_line(r#"{"five_hour":{"utilization":0.2,"resetsAt":1796729400}}"#);

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::FiveHours, 0.2, QuotaStatus::Unknown)]
            }])
        );
    }

    #[test]
    fn quota_window_with_a_new_status_keeps_its_usage() {
        let line = rate_limit_line(
            r#"{"seven_day":{"utilization":0.97,"resetsAt":1796729400,"status":"allowed_warning_overage"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::SevenDays, 0.97, QuotaStatus::Unknown)]
            }])
        );
    }

    #[test]
    fn quota_window_without_utilization_keeps_an_unknown_usage() {
        let line = rate_limit_line(r#"{"five_hour":{"resetsAt":1796729400,"status":"allowed"}}"#);

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![QuotaWindow {
                    period: QuotaPeriod::FiveHours,
                    used_fraction: None,
                    resets_at_epoch_seconds: 1796729400,
                    status: QuotaStatus::Allowed,
                }]
            }])
        );
    }

    #[test]
    fn rate_limit_without_windows_falls_back_to_its_main_limit() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{
            "status":"allowed_warning","resetsAt":1796729400,"rateLimitType":"seven_day"}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![QuotaWindow {
                    period: QuotaPeriod::SevenDays,
                    used_fraction: None,
                    resets_at_epoch_seconds: 1796729400,
                    status: QuotaStatus::NearLimit,
                }]
            }])
        );
    }

    #[test]
    fn rate_limit_without_any_usable_limit_produces_no_event() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{}}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn unusable_windows_fall_back_to_the_main_limit() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{
            "status":"rejected","resetsAt":1796729400,"rateLimitType":"five_hour",
            "unifiedWindows":{"five_hour":{"utilization":1.0}}}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![QuotaWindow {
                    period: QuotaPeriod::FiveHours,
                    used_fraction: None,
                    resets_at_epoch_seconds: 1796729400,
                    status: QuotaStatus::Exhausted,
                }]
            }])
        );
    }

    #[test]
    fn decimal_reset_time_is_accepted() {
        let line = rate_limit_line(
            r#"{"five_hour":{"utilization":0.5,"resetsAt":1796729400.0,"status":"allowed"}}"#,
        );

        let events = ClaudeStreamDecoder.decode(&line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::FiveHours, 0.5, QuotaStatus::Allowed)]
            }])
        );
    }

    #[test]
    fn main_limit_missing_from_the_windows_is_added() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{
            "status":"rejected","resetsAt":1796729400,"rateLimitType":"seven_day_opus",
            "unifiedWindows":{"five_hour":{"utilization":0.1,"resetsAt":1796729400,"status":"allowed"}}}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![
                    window(QuotaPeriod::FiveHours, 0.1, QuotaStatus::Allowed),
                    QuotaWindow {
                        period: QuotaPeriod::Other {
                            detail: "seven_day_opus".into()
                        },
                        used_fraction: None,
                        resets_at_epoch_seconds: 1796729400,
                        status: QuotaStatus::Exhausted,
                    },
                ]
            }])
        );
    }

    #[test]
    fn main_limit_already_in_the_windows_is_not_repeated() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{
            "status":"allowed","resetsAt":1796729400,"rateLimitType":"five_hour",
            "unifiedWindows":{"five_hour":{"utilization":0.1,"resetsAt":1796729400,"status":"allowed"}}}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::Quota {
                windows: vec![window(QuotaPeriod::FiveHours, 0.1, QuotaStatus::Allowed)]
            }])
        );
    }
}
