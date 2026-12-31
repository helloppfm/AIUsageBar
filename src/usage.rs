use chrono::{DateTime, Local};
use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use walkdir::WalkDir;

pub const NAMES: [&str; 4] = ["Codex", "Claude", "Grok", "AGY"];
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub label: &'static str,
    pub percent: f64,
    pub reset: Option<i64>,
}
impl Limit {
    // Round up so a live limit never shows 0:00 during its final minute.
    pub fn minutes_left(&self, at: i64) -> Option<u64> {
        self.reset
            .filter(|&end| end > at)
            .map(|end| end.abs_diff(at).div_ceil(60))
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Ready,
    Loading,
    Unavailable,
    NoCli,
    Failed,
    Timeout,
    Ineligible,
    Unsupported,
}
#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub tokens: Option<u64>,
    pub last: i64,
    pub limits: Vec<Limit>,
    pub sampled: i64,
    pub status: Status,
}
pub type Snapshot = [Reading; 4];
pub fn now() -> i64 {
    Local::now().timestamp()
}
pub fn date(t: i64, fmt: &str) -> String {
    DateTime::from_timestamp(t, 0)
        .map(|t| t.with_timezone(&Local).format(fmt).to_string())
        .unwrap_or_default()
}
fn stamp(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(if n > 10_000_000_000 { n / 1000 } else { n });
    }
    DateTime::parse_from_rfc3339(v.as_str()?)
        .ok()
        .map(|t| t.timestamp())
}
impl Reading {
    fn limit(&mut self, label: &'static str, percent: Option<f64>, reset: &Value) {
        if let Some(percent) = percent.filter(|p| (0.0..=100.0).contains(p)) {
            self.limits.push(Limit {
                label,
                percent,
                reset: stamp(reset),
            });
        }
    }
    pub fn clock_changed(&self, before: i64, at: i64) -> bool {
        self.limits.iter().any(|v| {
            if v.reset.is_some() {
                v.minutes_left(before) != v.minutes_left(at)
            } else {
                (self.sampled > before - 3600) != (self.sampled > at - 3600)
            }
        })
    }
    pub fn active(&self) -> impl Iterator<Item = &Limit> {
        let t = now();
        self.limits
            .iter()
            .filter(move |v| v.reset.map_or(self.sampled > t - 3600, |end| end > t))
    }
    pub fn preferred(&self, mode: u8) -> Option<&Limit> {
        if mode == 2 {
            return None;
        }
        self.active()
            .find(|v| v.label == if mode == 1 { "7d" } else { "5h" })
            .or_else(|| self.active().next())
    }
    pub(crate) fn add(&mut self, ts: i64, count: u64, start: i64) {
        self.last = self.last.max(ts);
        if ts >= start {
            self.tokens = Some(self.tokens.unwrap_or_default().saturating_add(count))
        }
    }
    fn codex(&mut self, r: &Value, ts: i64) {
        if r["limit_id"].as_str().is_some_and(|id| id != "codex")
            || ts < self.sampled
            || !r["primary"].is_object()
        {
            return;
        }
        self.sampled = ts;
        self.limits.clear();
        for key in ["primary", "secondary"] {
            let slot = &r[key];
            self.limit(
                codex_label(&slot["window_minutes"]),
                slot["used_percent"].as_f64(),
                &slot["resets_at"],
            );
        }
    }
    fn codex_live(&mut self, response: &Value) {
        let result = &response["result"];
        let named = &result["rateLimitsByLimitId"]["codex"];
        let r = if named.is_object() {
            named
        } else {
            &result["rateLimits"]
        };
        if r["limitId"].as_str().is_some_and(|id| id != "codex") {
            return;
        }
        for key in ["primary", "secondary"] {
            let slot = &r[key];
            self.limit(
                codex_label(&slot["windowDurationMins"]),
                slot["usedPercent"].as_f64(),
                &slot["resetsAt"],
            );
        }
        if !self.limits.is_empty() {
            self.sampled = now();
            self.status = Status::Ready;
        }
    }
    // Keep whichever limits were sampled last: the live response or a newer local record.
    pub fn adopt_newer(&mut self, live: &Reading) {
        if !live.limits.is_empty() && live.sampled >= self.sampled {
            self.sampled = live.sampled;
            self.limits.clone_from(&live.limits);
        }
    }
    fn claude(&mut self, c: &Value) {
        self.sampled = stamp(&c["fetchedAtMs"]).unwrap_or_default();
        for (key, label) in [("five_hour", "5h"), ("seven_day", "7d")] {
            let slot = &c["utilization"][key];
            self.limit(
                label,
                slot["utilization_precise"]
                    .as_f64()
                    .or_else(|| slot["utilization"].as_f64()),
                &slot["resets_at"],
            )
        }
    }
    fn plan(&mut self, i: usize, v: &Value) {
        self.sampled = now();
        if i == 2 && v["status"] == "ok" {
            let label = match v["period"].as_str() {
                Some("weekly") => "7d",
                Some("daily") => "1d",
                _ => "limit",
            };
            self.limit(label, v["usedPercent"].as_f64(), &v["resetsAt"]);
        } else if i == 3
            && let Some(groups) = v.pointer("/command/data/groups").and_then(Value::as_array)
        {
            // AGY has independent model pools. Never combine them into one percentage.
            for g in groups {
                if !g["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains("gemini")
                {
                    continue;
                }
                for b in g["buckets"].as_array().into_iter().flatten() {
                    let window = b["window"].as_str().unwrap_or_default().to_lowercase();
                    let label = if window.contains("week") {
                        "7d"
                    } else if window.contains("hour") || window == "5h" {
                        "5h"
                    } else {
                        "limit"
                    };
                    self.limit(
                        label,
                        b["remaining_fraction"].as_f64().map(|p| 100.0 * (1.0 - p)),
                        &b["reset_time"],
                    );
                }
            }
        }
        self.limits.sort_by_key(|v| v.label != "5h");
        self.status = if self.limits.is_empty() {
            Status::Unavailable
        } else {
            Status::Ready
        };
    }
}

fn codex_label(minutes: &Value) -> &'static str {
    match minutes.as_i64() {
        Some(300) => "5h",
        Some(10080) => "7d",
        _ => "limit",
    }
}

fn parse_log(file: impl Read, i: usize, start: i64, seen: &mut HashSet<String>) -> Reading {
    let mut r = Reading::default();
    let mut previous = None;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        if !matches!(reader.read_line(&mut line), Ok(1..)) {
            break;
        }
        if !line.contains(["token_count", "\"usage\"", "turn_completed"][i]) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(ts) = stamp(&v["timestamp"]) else {
            continue;
        };
        match i {
            0 => {
                let p = &v["payload"];
                if p["type"] != "token_count" {
                    continue;
                }
                r.codex(&p["rate_limits"], ts);
                let info = &p["info"];
                let Some(n) = info["total_token_usage"]["total_tokens"].as_u64() else {
                    continue;
                };
                // Rate limit events may repeat the last generation's cumulative totals.
                let delta = match previous {
                    Some(prev) if prev <= n => n - prev,
                    _ => info["last_token_usage"]["total_tokens"]
                        .as_u64()
                        .unwrap_or(n),
                };
                previous = Some(n);
                r.add(ts, delta, start);
            }
            1 => {
                if v["type"] != "assistant" {
                    continue;
                }
                let m = &v["message"];
                let u = &m["usage"];
                if !u["output_tokens"].is_number() {
                    continue;
                }
                if let Some(id) = m["id"].as_str()
                    && !seen.insert(format!("{}:{id}", v["requestId"]))
                {
                    continue;
                }
                let total = [
                    "input_tokens",
                    "output_tokens",
                    "cache_read_input_tokens",
                    "cache_creation_input_tokens",
                ]
                .iter()
                .filter_map(|k| u[*k].as_u64())
                .fold(0u64, u64::saturating_add);
                if total > 0 {
                    r.add(ts, total, start)
                }
            }
            _ => {
                let u = &v["params"]["update"];
                if u["sessionUpdate"] == "turn_completed"
                    && let Some(n) = u["usage"]["totalTokens"].as_u64()
                {
                    if let Some(id) = u["prompt_id"].as_str()
                        && !seen.insert(id.into())
                    {
                        continue;
                    }
                    r.add(ts, n, start);
                }
            }
        }
    }
    r
}

fn home(key: &str, default: PathBuf) -> PathBuf {
    env::var_os(key)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(default)
}
fn profile() -> PathBuf {
    home("USERPROFILE", PathBuf::new())
}

type Cached = (i64, Vec<(PathBuf, SystemTime, u64)>, Reading);
#[derive(Default)]
pub struct Logs {
    // Cache only aggregate numbers. Refresh on a file change or at local midnight.
    cache: [Option<Cached>; 4],
}
impl Logs {
    pub fn read(&mut self) -> Snapshot {
        let user = profile();
        let claude = home("CLAUDE_CONFIG_DIR", user.join(".claude"));
        let roots = [
            home("CODEX_HOME", user.join(".codex")).join("sessions"),
            claude.join("projects"),
            home("GROK_HOME", user.join(".grok")).join("sessions"),
            user.join(".gemini/antigravity-cli/conversations"),
        ];
        let today = Local::now().date_naive();
        let start = today
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .map(|v| v.timestamp())
            .unwrap_or(now() - 86400);
        let mut out = Snapshot::default();
        for (i, root) in roots.iter().enumerate() {
            let mut files = Vec::new();
            if !root.is_dir() {
                continue;
            }
            for entry in WalkDir::new(root).into_iter().flatten() {
                if !entry.file_type().is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy();
                if !match i {
                    2 => name == "updates.jsonl",
                    3 => name.ends_with(".db"),
                    _ => name.ends_with(".jsonl"),
                } {
                    continue;
                }
                if let Ok(meta) = entry.metadata()
                    && let Ok(time) = meta.modified()
                {
                    files.push((entry.into_path(), time, meta.len()));
                }
            }
            files.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            // Include the most recent older session to show its last activity.
            let recent = files
                .iter()
                .take_while(|f| DateTime::<Local>::from(f.1).timestamp() >= start)
                .count();
            files.truncate(recent + 2);
            if let Some((day, prev, r)) = &self.cache[i]
                && *day == start
                && *prev == files
            {
                out[i] = r.clone();
                continue;
            }
            let mut seen = HashSet::new();
            let r = &mut out[i];
            for (path, _, _) in &files {
                let part = if i == 3 {
                    let Some(p) = crate::agy::read(path, start) else {
                        continue;
                    };
                    p
                } else {
                    let Ok(f) = fs::File::open(path) else {
                        continue;
                    };
                    parse_log(f, i, start, &mut seen)
                };
                if part.last > 0 {
                    r.last = r.last.max(part.last);
                    r.tokens = Some(
                        r.tokens
                            .unwrap_or(0)
                            .saturating_add(part.tokens.unwrap_or(0)),
                    );
                }
                if part.sampled > r.sampled {
                    r.limits = part.limits;
                    r.sampled = part.sampled;
                }
            }
            self.cache[i] = Some((start, files, r.clone()));
        }
        let config = if env::var_os("CLAUDE_CONFIG_DIR").is_some() {
            claude.join(".claude.json")
        } else {
            user.join(".claude.json")
        };
        if let Ok(file) = fs::File::open(config)
            && let Ok(v) = serde_json::from_reader::<_, Value>(BufReader::new(file))
        {
            out[1].claude(&v["cachedUsageUtilization"]);
        }
        out
    }
}

fn codex_exe() -> Option<PathBuf> {
    // npm puts only script shims on PATH. Find the native executable behind them.
    const NPM: &str = "node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe";
    let path = env::var_os("PATH").unwrap_or_default();
    let user = profile();
    env::split_paths(&path)
        .chain([
            home("APPDATA", user.join("AppData/Roaming")).join("npm"),
            home("LOCALAPPDATA", user.join("AppData/Local")).join("OpenAI/Codex/bin"),
        ])
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| [dir.join("codex.exe"), dir.join(NPM)])
        .find(|p| p.is_file())
}

// Ask a short-lived Codex app server for account limits. This starts no session or model turn.
pub fn query_codex() -> Reading {
    let mut r = Reading {
        status: Status::Failed,
        ..Default::default()
    };
    let Some(path) = codex_exe() else {
        r.status = Status::NoCli;
        return r;
    };
    let Ok(mut child) = Command::new(path)
        .args(["app-server", "--stdio"])
        .current_dir(profile())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
    else {
        return r;
    };
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let response = BufReader::new(stdout.take(1024 * 1024))
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
            .find(|v| v["id"] == 2);
        let _ = tx.send(response);
    });
    let requests = concat!(
        r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"ai-usage-bar","version":""#,
        env!("CARGO_PKG_VERSION"),
        r#""}}}"#,
        "\n",
        r#"{"method":"initialized"}"#,
        "\n",
        r#"{"id":2,"method":"account/rateLimits/read"}"#,
        "\n"
    );
    if stdin.write_all(requests.as_bytes()).is_ok() {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(Some(v)) => r.codex_live(&v),
            Err(mpsc::RecvTimeoutError::Timeout) => r.status = Status::Timeout,
            _ => {}
        }
    }
    // Closing stdin asks the server to exit. Never leave it running.
    drop(stdin);
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return r;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    r
}

// Use the CLI's own login. Resolve absolute executable paths, never via a shell or the working directory.
pub fn query(i: usize) -> Reading {
    let exe = if i == 2 { "grok.exe" } else { "agy.exe" };
    let usual = if i == 2 {
        profile().join(".grok/bin")
    } else {
        home("LOCALAPPDATA", profile().join("AppData/Local")).join("agy/bin")
    };
    let Some(path) = std::iter::once(usual)
        .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default()))
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(exe))
        .find(|p| p.is_file())
    else {
        return Reading {
            status: Status::NoCli,
            ..Default::default()
        };
    };
    let mut r = Reading {
        status: Status::Failed,
        ..Default::default()
    };
    let Ok(mut child) = Command::new(path)
        .args(["usage", "--json"])
        .current_dir(profile())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x08000000)
        .spawn()
    else {
        return r;
    };
    let read = |pipe: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.take(256 * 1024).read_to_end(&mut bytes);
            bytes
        })
    };
    let stdout = read(Box::new(child.stdout.take().unwrap()));
    let stderr = read(Box::new(child.stderr.take().unwrap()));
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(15) => {
                thread::sleep(Duration::from_millis(100))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                r.status = Status::Timeout;
                return r;
            }
        }
    }
    let data = stdout.join().unwrap_or_default();
    let error = String::from_utf8_lossy(&stderr.join().unwrap_or_default()).to_lowercase();
    if error.contains("not eligible") {
        r.status = Status::Ineligible
    } else if error.contains("can't show") {
        r.status = Status::Unsupported
    } else if let Ok(v) = serde_json::from_slice(&data) {
        r.plan(i, &v)
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn parse(i: usize, lines: &[Value]) -> Reading {
        let mut bytes = String::from("malformed\n");
        for line in lines {
            bytes.push_str(&line.to_string());
            bytes.push('\n')
        }
        parse_log(bytes.as_bytes(), i, 100, &mut HashSet::new())
    }
    #[test]
    fn codex_deltas_crossing_midnight() {
        let event = |timestamp, total| {
            json!({"timestamp":timestamp,"payload":{"type":"token_count","info":{
            "total_token_usage":{"total_tokens":total},"last_token_usage":{"total_tokens":10}},
            "rate_limits":{"primary":{"used_percent":27,"window_minutes":300,"resets_at":now()+100}}}})
        };
        let r = parse(
            0,
            &[
                event(99, 60),
                event(100, 70),
                event(102, 70),
                event(105, 80),
            ],
        );
        assert_eq!(r.tokens, Some(20));
        assert_eq!(r.preferred(0).unwrap().percent, 27.);
    }
    #[test]
    fn codex_live_limits_yield_to_newer_records() {
        let slot =
            |used, mins| json!({"usedPercent":used,"windowDurationMins":mins,"resetsAt":now()+100});
        let mut live = Reading::default();
        live.codex_live(&json!({"id":2,"result":{
            "rateLimits":{"limitId":"other","primary":slot(5, 300)},
            "rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":slot(99, 300),"secondary":slot(18, 10080)}}}}));
        assert_eq!(live.preferred(0).unwrap().percent, 99.);
        assert_eq!(live.preferred(1).unwrap().percent, 18.);

        let mut log = Reading::default();
        let record =
            json!({"primary":{"used_percent":97,"window_minutes":300,"resets_at":now()+100}});
        log.codex(&record, live.sampled - 60);
        log.adopt_newer(&live);
        assert_eq!(log.preferred(0).unwrap().percent, 99.);
        log.codex(&record, live.sampled + 60);
        log.adopt_newer(&live);
        assert_eq!(log.preferred(0).unwrap().percent, 97.);
    }
    #[test]
    fn codex_errors_keep_logged_limits() {
        let mut live = Reading::default();
        live.codex_live(&json!({"id":2,"error":{"code":-32600,"message":"not signed in"}}));
        assert!(live.limits.is_empty());
        let mut log = Reading::default();
        log.codex(
            &json!({"primary":{"used_percent":97,"window_minutes":300,"resets_at":now()+100}}),
            100,
        );
        log.adopt_newer(&live);
        assert_eq!(log.preferred(0).unwrap().percent, 97.);
    }
    #[test]
    #[ignore]
    fn codex_live_query() {
        let r = query_codex();
        println!("{r:?}");
        assert_eq!(r.status, Status::Ready);
    }
    #[test]
    fn claude_deduplicates_content_blocks() {
        let event = json!({"timestamp":120,"type":"assistant","requestId":"r","message":{"id":"m","usage":{
            "input_tokens":50,"output_tokens":10,"cache_creation_input_tokens":20,"cache_read_input_tokens":80}}});
        assert_eq!(parse(1, &[event.clone(), event]).tokens, Some(160));
    }
    #[test]
    fn expired_limits_are_not_reported() {
        let mut r = Reading::default();
        r.claude(&json!({"fetchedAtMs":now()*1000,"utilization":{"five_hour":{"utilization":12,"resets_at":now()-1},
            "seven_day":{"utilization_precise":52.3,"resets_at":now()+500}}}));
        assert_eq!(r.preferred(0).unwrap().label, "7d");
        assert_eq!(r.preferred(1).unwrap().percent, 52.3);
        assert!(r.preferred(2).is_none());
    }
    #[test]
    fn grok_plan_and_local_turn() {
        let mut r = Reading::default();
        r.plan(
            2,
            &json!({"status":"ok","usedPercent":43,"period":"weekly","resetsAt":now()+10}),
        );
        assert_eq!(r.preferred(0).unwrap().percent, 43.);
        let event = json!({"timestamp":120,"params":{"update":{"sessionUpdate":"turn_completed","prompt_id":"a","usage":{"totalTokens":1234}}}});
        assert_eq!(parse(2, &[event.clone(), event]).tokens, Some(1234));
    }
    #[test]
    fn agy_converts_remaining_and_selects_gemini() {
        let mut r = Reading::default();
        r.plan(3,&json!({"command":{"data":{"groups":[
            {"name":"Gemini Models","buckets":[{"window":"weekly","remaining_fraction":0.5},{"window":"five_hour","remaining_fraction":0.75}]},
            {"name":"Other models","buckets":[{"window":"weekly","remaining_fraction":0.99}]}]}}}));
        assert_eq!(r.preferred(0).unwrap().percent, 25.);
        assert_eq!(r.preferred(1).unwrap().percent, 50.);
        assert_eq!(r.active().count(), 2);
    }
    #[test]
    fn missing_invalid_and_zero_differ() {
        let mut r = Reading::default();
        r.plan(2, &json!({"status":"noBillingData","usedPercent":0}));
        assert!(r.active().next().is_none());
        r.plan(2, &json!({"status":"ok","usedPercent":150}));
        assert!(r.active().next().is_none());
        r.plan(2, &json!({"status":"ok","usedPercent":0}));
        assert_eq!(r.active().next().unwrap().percent, 0.);
        assert_eq!(r.tokens, None);
    }
}

#[cfg(test)]
mod timer_tests {
    use super::*;
    #[test]
    fn timer_tracks_minute_boundaries_and_expiration() {
        let l = Limit {
            label: "5h",
            percent: 100.,
            reset: Some(1023),
        };
        let r = Reading {
            limits: vec![l],
            ..Default::default()
        };
        assert_eq!(l.minutes_left(962), Some(2));
        assert!(r.clock_changed(962, 963));
        assert!(!r.clock_changed(963, 1022));
        assert_eq!(l.minutes_left(1022), Some(1));
        assert!(r.clock_changed(1022, 1023));
        assert_eq!(l.minutes_left(1023), None);
        assert!(!r.clock_changed(1023, 1024));
        assert!(r.clock_changed(1024, 800));
    }

    #[test]
    fn unavailable_reset_has_no_invented_countdown() {
        let l = Limit {
            label: "7d",
            percent: 10.,
            reset: None,
        };
        let r = Reading {
            limits: vec![l],
            sampled: 300,
            ..Default::default()
        };
        assert_eq!(l.minutes_left(400), None);
        assert!(!r.clock_changed(400, 500));
        assert!(r.clock_changed(3899, 3900));
    }
}
