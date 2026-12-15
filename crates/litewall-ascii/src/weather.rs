use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
};

const WEATHER_TTL: Duration = Duration::from_secs(15 * 60);
const WEATHER_RETRY_TTL: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherIcon {
    Sun,
    Moon,
    Partly,
    Cloud,
    Rain,
    Snow,
    Thunder,
    Fog,
}

#[derive(Clone, Debug)]
pub struct WeatherState {
    pub temp_c: Option<i32>,
    pub label: &'static str,
    pub icon: WeatherIcon,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            temp_c: None,
            label: "WEATHER",
            icon: WeatherIcon::Cloud,
        }
    }
}

pub struct WeatherFetcher {
    state: Arc<Mutex<WeatherState>>,
    last_attempt: Option<Instant>,
    has_data: Arc<Mutex<bool>>,
    in_flight: Arc<Mutex<bool>>,
}

impl WeatherFetcher {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(WeatherState::default())),
            last_attempt: None,
            has_data: Arc::new(Mutex::new(false)),
            in_flight: Arc::new(Mutex::new(false)),
        }
    }

    pub fn snapshot(&mut self) -> WeatherState {
        let ok = self.has_data.lock().map(|g| *g).unwrap_or(false);
        let ttl = if ok { WEATHER_TTL } else { WEATHER_RETRY_TTL };
        let should_fetch = self
            .last_attempt
            .map(|t| t.elapsed() >= ttl)
            .unwrap_or(true);
        if should_fetch {
            if let Ok(mut busy) = self.in_flight.lock() {
                if !*busy {
                    *busy = true;
                    self.last_attempt = Some(Instant::now());
                    let state = Arc::clone(&self.state);
                    let has_data = Arc::clone(&self.has_data);
                    let in_flight = Arc::clone(&self.in_flight);
                    std::thread::spawn(move || {
                        if let Some(next) = fetch_kanpur_weather() {
                            if let Ok(mut guard) = state.lock() {
                                *guard = next;
                            }
                            if let Ok(mut d) = has_data.lock() {
                                *d = true;
                            }
                        }
                        if let Ok(mut b) = in_flight.lock() {
                            *b = false;
                        }
                    });
                }
            }
        }
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

fn describe_wmo(code: i32, is_day: bool) -> (&'static str, WeatherIcon) {
    match code {
        0 => ("CLEAR", if is_day { WeatherIcon::Sun } else { WeatherIcon::Moon }),
        1 => (
            "MOSTLY CLEAR",
            if is_day {
                WeatherIcon::Partly
            } else {
                WeatherIcon::Moon
            },
        ),
        2 => ("PARTLY CLOUDY", WeatherIcon::Partly),
        3 => ("CLOUDY", WeatherIcon::Cloud),
        45 | 48 => ("FOGGY", WeatherIcon::Fog),
        51..=57 => ("DRIZZLE", WeatherIcon::Rain),
        61..=67 | 80..=82 => ("RAIN", WeatherIcon::Rain),
        71..=77 | 85 | 86 => ("SNOW", WeatherIcon::Snow),
        c if c >= 95 => ("THUNDER", WeatherIcon::Thunder),
        _ => ("CLOUDY", WeatherIcon::Cloud),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fetch_kanpur_weather() -> Option<WeatherState> {
    let body = http_get_https(
        "api.open-meteo.com",
        "/v1/forecast?latitude=26.4499&longitude=80.3319&current=temperature_2m,weather_code,is_day",
    )?;
    // Parse "current":{...} section to avoid matching "current_units"
    let current_pos = body.find("\"current\":")?;
    let section = &body[current_pos..];
    let temp = extract_json_f64(section, "\"temperature_2m\":")?.round() as i32;
    let code = extract_json_f64(section, "\"weather_code\":")? as i32;
    let is_day = extract_json_f64(section, "\"is_day\":").unwrap_or(1.0) >= 0.5;
    let (label, icon) = describe_wmo(code, is_day);
    Some(WeatherState {
        temp_c: Some(temp),
        label,
        icon,
    })
}

fn extract_json_f64(haystack: &str, key: &str) -> Option<f64> {
    let start = haystack.find(key)? + key.len();
    let rest = haystack[start..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

fn http_get_https(host: &str, path: &str) -> Option<String> {
    unsafe {
        let ua = wide("LiteWallpaper/2.1");
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(h_session, 5000, 5000, 5000, 5000);
        let host_w = wide(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }
        let verb = wide("GET");
        let path_w = wide(path);
        let h_request = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let headers = wide("Accept: application/json\r\n");
        let ok = WinHttpSendRequest(
            h_request,
            Some(&headers[..headers.len() - 1]),
            None,
            0,
            0,
            0,
        )
        .is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();
        let mut out = Vec::new();
        if ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(h_request, buf.as_mut_ptr() as *mut _, avail, &mut read).is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&buf[..read as usize]);
            }
        }
        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        if out.is_empty() {
            None
        } else {
            String::from_utf8(out).ok()
        }
    }
}
