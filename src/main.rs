use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

mod notification;

use notification::notify_ip_changed;

/// URL that returns the public IP as plain text.
const IP_API: &str = "https://api.ipify.org?format=text";

/// How often we poll the IP (seconds). 300 s = 5 min.
const POLL_INTERVAL: u64 = 300;

/// File that stores the last seen IP.
fn state_file() -> PathBuf {
    let mut path = dirs::state_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    path.push("ip-watch");
    fs::create_dir_all(&path).expect("Couldn't create ip-watch state directory");

    path.push("ip-watch.last");
    path
}

/// Read the previously stored IP (if any).
fn read_last_ip() -> Option<String> {
    fs::read_to_string(state_file())
        .ok()
        .map(|s| s.trim().to_owned())
}

/// Write the current IP to the state file.
fn write_current_ip(ip: &str) {
    if let Err(e) = fs::write(state_file(), ip) {
        eprintln!("Failed to write current IP");
        eprintln!("{e}");
    }
}

/// Retrieve the current public IP using the external service.
fn fetch_current_ip() -> Option<String> {
    let resp = match reqwest::blocking::get(IP_API) {
        Err(e) => {
            eprintln!("{e}");
            return None;
        },
        Ok(resp) => resp,
    };
    if resp.status().is_success() {
        resp.text().ok().map(|t| t.trim().to_owned())
    } else {
        None
    }
}

/// URL that we want to link to when the IP changes.
const OPENDNS_SETTINGS_URL: &str = "https://dashboard.opendns.com/settings";

/// Open the OpenDNS settings page in the browser
fn open_settings_page() {
    if let Err(e) = open::that(OPENDNS_SETTINGS_URL) {
        eprintln!("Failed to open OpenDNS settings page");
        eprintln!("{e}");
    }
}

fn main() {
    // Run the loop in a background thread so the process can be started
    // from a systemd user service without blocking systemd.
    thread::spawn(|| {
        loop {
            match fetch_current_ip() {
                None => eprintln!("Failed to fetch public IP"),
                Some(current_ip) => {
                    eprintln!("Reported IP is: {current_ip}");
                    if let Some(prev) = read_last_ip() {
                        if prev != current_ip {
                            // IP changed, notify the user
                            eprintln!("IP changed from previous: {prev}");
                            notify_ip_changed(&prev, &current_ip, open_settings_page, || {
                                // Store the newest value for the next iteration
                                write_current_ip(&current_ip);
                            });
                        }
                    } else {
                        eprintln!("No previous IP stored. Writing to disk");
                        write_current_ip(&current_ip);
                    }
                },
            }

            thread::sleep(Duration::from_secs(POLL_INTERVAL));
        }
    });

    // Keep the process alive
    loop {
        thread::park();
    }
}
