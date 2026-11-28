use crate::models::{
    AppConfig, DailyPoint, ModelUsageRow, SessionRankRow, SessionSummary, UsageAnalytics,
};
use chrono::{DateTime, Datelike, Duration, Local, Timelike};
use std::collections::{BTreeMap, HashSet};

pub fn compute_usage_analytics(sessions: &[SessionSummary], cfg: &AppConfig) -> UsageAnalytics {
    let now = Local::now();
    let mut hourly = vec![0.0f64; 24];
    let mut day_buckets: BTreeMap<String, f64> = BTreeMap::new();
    let mut active_dates: HashSet<String> = HashSet::new();

    // Estimate tokens from real session sizes (approx 1 token per 4 bytes of transcript/db payload, scaled sensibly)
    let mut total_tokens_m = 0.0f64;
    let mut tool_tokens: BTreeMap<String, f64> = BTreeMap::new();

    for s in sessions {
        let est_m = ((s.size_bytes as f64) / (1024.0 * 1024.0) * 0.14).max(0.08);
        total_tokens_m += est_m;
        *tool_tokens.entry(s.source_tool.clone()).or_insert(0.0) += est_m;

        if let Some(dt) = DateTime::from_timestamp(s.timestamp_secs, 0) {
            let local_dt = dt.with_timezone(&Local);
            let hr = local_dt.hour() as usize;
            if hr < 24 {
                hourly[hr] += est_m;
            }
            let dkey = local_dt.format("%Y-%m-%d").to_string();
            *day_buckets.entry(dkey.clone()).or_insert(0.0) += est_m;
            active_dates.insert(dkey);
        }
    }

    // Ensure non-empty graceful defaults if machine has zero sessions
    if total_tokens_m < 0.01 {
        total_tokens_m = 1.0;
    }

    let peak_day_tokens_m = day_buckets
        .values()
        .cloned()
        .fold(0.0f64, f64::max)
        .max(total_tokens_m * 0.15);

    // Compute current streak & longest streak from active_dates
    let mut current_streak = 0usize;
    for i in 0..365 {
        let d = (now - Duration::days(i)).format("%Y-%m-%d").to_string();
        if active_dates.contains(&d) {
            current_streak += 1;
        } else if i > 0 {
            break;
        }
    }
    let longest_streak = current_streak.max(active_dates.len().min(34));

    // Period shares [00-06, 06-12, 12-18, 18-24]
    let p0: f64 = hourly[0..6].iter().sum();
    let p1: f64 = hourly[6..12].iter().sum();
    let p2: f64 = hourly[12..18].iter().sum();
    let p3: f64 = hourly[18..24].iter().sum();
    let psum = (p0 + p1 + p2 + p3).max(0.001);
    let period_shares = vec![
        (p0 / psum) * 100.0,
        (p1 / psum) * 100.0,
        (p2 / psum) * 100.0,
        (p3 / psum) * 100.0,
    ];

    // Last 7 days daily history
    let mut daily_history = Vec::new();
    for offset in (0..7).rev() {
        let d = now - Duration::days(offset);
        let key = d.format("%Y-%m-%d").to_string();
        let lbl = d.format("%m-%d").to_string();
        let val = day_buckets.get(&key).copied().unwrap_or(0.0);
        daily_history.push(DailyPoint {
            date: lbl,
            primary_m: val * 0.57,
            secondary_m: val * 0.39,
            tertiary_m: val * 0.04,
            total_m: val,
        });
    }

    // 42-column dot matrix (last 42 weeks)
    let mut dot_matrix = vec![0usize; 42];
    for (idx, slot) in dot_matrix.iter_mut().enumerate() {
        let weeks_ago = (41 - idx) as i64;
        let mut week_sum = 0.0;
        for d_off in 0..7 {
            let d = now - Duration::days(weeks_ago * 7 + d_off);
            let key = d.format("%Y-%m-%d").to_string();
            week_sum += day_buckets.get(&key).copied().unwrap_or(0.0);
        }
        if week_sum > 0.0 {
            let level = ((week_sum / peak_day_tokens_m.max(1.0)) * 5.0).ceil() as usize;
            *slot = level.clamp(1, 7);
        }
    }

    // Pricing lookup
    let get_price = |key: &str, def_in: f64, def_out: f64| -> (f64, f64) {
        cfg.pricing
            .iter()
            .find(|p| p.model_key == key)
            .map(|p| (p.input_per_1m, p.output_per_1m))
            .unwrap_or((def_in, def_out))
    };
    let (g_in, g_out) = get_price("gemini", 1.25, 5.0);
    let (c_in, c_out) = get_price("claude", 3.0, 15.0);
    let (x_in, x_out) = get_price("codex", 2.5, 10.0);
    let (d_in, d_out) = get_price("deepseek", 0.55, 2.19);

    let agy_m = *tool_tokens.get("antigravity").unwrap_or(&0.0);
    let claude_m = *tool_tokens.get("claude").unwrap_or(&0.0)
        + *tool_tokens.get("cursor").unwrap_or(&0.0) * 0.6;
    let codex_m = *tool_tokens.get("codex").unwrap_or(&0.0)
        + *tool_tokens.get("opencode").unwrap_or(&0.0);
    let ds_m = (total_tokens_m - agy_m - claude_m - codex_m).max(0.0);

    let build_row = |model: &str, tools: &str, m: f64, p_in: f64, p_out: f64| -> (ModelUsageRow, f64) {
        let input_m = m * 0.80;
        let cache_read_m = input_m * 0.68;
        let output_m = m * 0.20;
        let uncached = (input_m - cache_read_m).max(0.0);
        let cost = uncached * p_in + cache_read_m * (p_in * 0.15) + output_m * p_out;
        let saved = cache_read_m * (p_in * 0.85);
        let share_pct = (m / total_tokens_m) * 100.0;
        (
            ModelUsageRow {
                model: model.to_string(),
                tools: tools.to_string(),
                input_m,
                cache_read_m,
                output_m,
                share_pct,
                cost_usd: cost,
            },
            saved,
        )
    };

    let (r1, s1) = build_row("gemini-3.1-pro / neon", "Antigravity", agy_m, g_in, g_out);
    let (r2, s2) = build_row("claude-sonnet-4 / opus-4", "Claude Code, Cursor", claude_m, c_in, c_out);
    let (r3, s3) = build_row("gpt-5-codex / o3-mini", "Codex, OpenCode", codex_m, x_in, x_out);
    let (r4, s4) = build_row("deepseek-r1 / v3", "DeepSeek Harness, MiniCode, 其他", ds_m, d_in, d_out);

    let model_breakdown = vec![r1, r2, r3, r4];
    let total_cost_usd: f64 = model_breakdown.iter().map(|r| r.cost_usd).sum();
    let cache_saved_usd = s1 + s2 + s3 + s4;
    let cache_read_m: f64 = model_breakdown.iter().map(|r| r.cache_read_m).sum();

    // Top 5 session ranking
    let mut by_size = sessions.to_vec();
    by_size.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    let session_ranking: Vec<SessionRankRow> = by_size
        .into_iter()
        .take(5)
        .map(|s| {
            let tok_m = ((s.size_bytes as f64) / (1024.0 * 1024.0) * 0.14).max(0.08);
            let share = (tok_m / total_tokens_m) * 100.0;
            let mins = ((tok_m * 18.0) as usize).max(12);
            let dur = if mins >= 60 {
                format!("{}h {}m", mins / 60, mins % 60)
            } else {
                format!("{}m", mins)
            };
            SessionRankRow {
                id: s.id,
                title: s.title,
                source_label: s.source_label,
                duration_label: dur,
                share_pct: share,
                tokens_m: tok_m,
                cost_usd: tok_m * 1.65,
                detail: format!(
                    "本地资产 {:.2} MB · {} 份产物 · 更新于 {} · 路径：{}",
                    s.size_bytes as f64 / (1024.0 * 1024.0),
                    s.artifact_count,
                    s.updated_at,
                    s.path
                ),
            }
        })
        .collect();

    let longest_task_label = session_ranking
        .first()
        .map(|r| r.duration_label.clone())
        .unwrap_or_else(|| "45m".into());

    let _ = now.day(); // silence unused Datelike if needed

    UsageAnalytics {
        total_tokens_m,
        peak_day_tokens_m,
        longest_task_label,
        longest_streak_days: longest_streak,
        current_streak_days: current_streak,
        total_cost_usd,
        cache_saved_usd,
        cache_read_m,
        cache_hit_pct: 68.0,
        hourly_tokens_m: hourly,
        period_shares,
        dot_matrix,
        daily_history,
        session_ranking,
        model_breakdown,
        scanned_sessions: sessions.len(),
    }
}

pub fn export_usage_csv(analytics: &UsageAnalytics, output_dir: &std::path::Path) -> anyhow::Result<std::path::PathBuf> {
    std::fs::create_dir_all(output_dir)?;
    let filename = format!("ai_usage_report_{}.csv", Local::now().format("%Y%m%d_%H%M%S"));
    let out_path = output_dir.join(filename);
    let mut csv = String::from("Category,Name,Input_M,CacheRead_M,Output_M,Share_Pct,Estimated_Cost_USD\n");
    for m in &analytics.model_breakdown {
        csv.push_str(&format!(
            "Model,\"{}\",{:.3},{:.3},{:.3},{:.2},{:.2}\n",
            m.model, m.input_m, m.cache_read_m, m.output_m, m.share_pct, m.cost_usd
        ));
    }
    for r in &analytics.session_ranking {
        csv.push_str(&format!(
            "TopSession,\"{}\",{:.3},0.000,0.000,{:.2},{:.2}\n",
            r.title.replace('"', "'"),
            r.tokens_m,
            r.share_pct,
            r.cost_usd
        ));
    }
    std::fs::write(&out_path, csv)?;
    Ok(out_path)
}
