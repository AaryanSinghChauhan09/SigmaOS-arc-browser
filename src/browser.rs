//! Browser compatibility layer model: argv[0] → browser family
//! detection, profile-directory resolution, user-agent generation,
//! and command-line flag translation (Vivaldi/Arc-style shims).
#![forbid(unsafe_code)]

/// Browser engine family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFamily {
    Firefox,
    Chromium,
    Webkit,
    Gecko,
}

impl BrowserFamily {
    /// User-agent engine token.
    pub fn engine_token(self) -> &'static str {
        match self {
            Self::Firefox => "Gecko/20100101 Firefox",
            Self::Chromium => "Chrome",
            Self::Webkit => "AppleWebKit",
            Self::Gecko => "Gecko",
        }
    }

    /// Whether it uses Chromium-style `--flag=value` args.
    pub fn uses_chromium_flags(self) -> bool {
        matches!(self, Self::Chromium | Self::Webkit)
    }
}

/// A known browser binary → family + profile dir convention.
#[derive(Debug, Clone, Copy)]
pub struct BrowserSpec {
    /// argv[0] basename candidates.
    pub names: &'static [&'static str],
    pub family: BrowserFamily,
    /// XDG config dir under ~/.config (or platform equivalent).
    pub config_dir: &'static str,
    /// Display name.
    pub display: &'static str,
}

/// Registry of browsers the compat layer knows about.
pub const BROWSERS: &[BrowserSpec] = &[
    BrowserSpec {
        names: &["firefox", "firefox-esr", "firefox-nightly"],
        family: BrowserFamily::Firefox,
        config_dir: "firefox",
        display: "Firefox",
    },
    BrowserSpec {
        names: &["google-chrome", "google-chrome-stable", "chrome"],
        family: BrowserFamily::Chromium,
        config_dir: "google-chrome",
        display: "Google Chrome",
    },
    BrowserSpec {
        names: &["chromium", "chromium-browser"],
        family: BrowserFamily::Chromium,
        config_dir: "chromium",
        display: "Chromium",
    },
    BrowserSpec {
        names: &["vivaldi", "vivaldi-stable"],
        family: BrowserFamily::Chromium,
        config_dir: "vivaldi",
        display: "Vivaldi",
    },
    BrowserSpec {
        names: &["arc", "arc-browser"],
        family: BrowserFamily::Chromium,
        config_dir: "arc",
        display: "Arc",
    },
    BrowserSpec {
        names: &["brave", "brave-browser"],
        family: BrowserFamily::Chromium,
        config_dir: "BraveSoftware/Brave-Browser",
        display: "Brave",
    },
    BrowserSpec {
        names: &["opera"],
        family: BrowserFamily::Chromium,
        config_dir: "opera",
        display: "Opera",
    },
    BrowserSpec {
        names: &["epiphany", "gnome-web"],
        family: BrowserFamily::Webkit,
        config_dir: "epiphany",
        display: "Epiphany",
    },
];

/// Identify a browser from argv[0] basename.
pub fn detect_argv0(argv0: &str) -> Option<&'static BrowserSpec> {
    let base = argv0.rsplit('/').next().unwrap_or(argv0).to_lowercase();
    // strip version suffix like "firefox-128.0" or "chrome_crashpad"
    let base = base
        .trim_end_matches("-stable")
        .trim_end_matches("-nightly")
        .trim_end_matches("-esr");
    BROWSERS.iter().find(|b| b.names.contains(&base))
}

/// Fallback: detect by command name without path.
pub fn detect_cmd(cmd: &str) -> Option<&'static BrowserSpec> {
    detect_argv0(cmd)
}

// ---------- argv0 compat dispatch ----------

/// A resolved browser invocation.
#[derive(Debug, Clone)]
pub struct BrowserInvocation {
    pub browser: &'static BrowserSpec,
    /// Resolved binary path candidate.
    pub binary: String,
    /// Translated args.
    pub args: Vec<String>,
    /// Profile dir to use (XDG config relative).
    pub profile_dir: String,
    /// Notes about translations applied.
    pub notes: Vec<String>,
}

/// Translate args from a "foreign" argv0 convention to the target
/// browser's flags. Currently handles:
/// - `--new-window <url>` → chromium `--new-window` (same)
/// - firefox `-new-window url` → chromium `--new-window=url`
/// - `-P "Profile Name"` (firefox) → chromium `--profile-directory="Name"`
/// - `--profile <path>` passthrough
pub fn translate_args(family: BrowserFamily, args: &[String]) -> (Vec<String>, Vec<String>) {
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-new-window" if family == BrowserFamily::Firefox => {
                out.push("--new-window".into());
                if let Some(url) = args.get(i + 1) {
                    out.push(url.clone());
                    i += 1;
                }
                notes.push("-new-window -> --new-window".into());
            }
            "-P" if family == BrowserFamily::Firefox => {
                if let Some(prof) = args.get(i + 1) {
                    out.push(format!("--profile-directory=\"{prof}\""));
                    i += 1;
                    notes.push("-P profile -> --profile-directory".into());
                }
            }
            "-no-remote" | "-new-instance" if family == BrowserFamily::Firefox => {
                notes.push(format!("{a} ignored (chromium has no equivalent)"));
            }
            _ => out.push(a.clone()),
        }
        i += 1;
    }
    (out, notes)
}

/// Build an invocation for a detected browser.
pub fn build_invocation(argv0: &str, args: &[String], home: &str) -> Option<BrowserInvocation> {
    let spec = detect_argv0(argv0)?;
    let binary = format!("/usr/bin/{}", spec.names[0]);
    let (targs, notes) = translate_args(spec.family, args);
    let profile_dir = format!("{}/.config/{}", home, spec.config_dir);
    Some(BrowserInvocation {
        browser: spec,
        binary,
        args: targs,
        profile_dir,
        notes,
    })
}

// ---------- user agent ----------

/// Generate a UA string for a browser spec + version + OS.
pub fn user_agent(spec: &BrowserSpec, version: &str, os: &str) -> String {
    match spec.family {
        BrowserFamily::Firefox => format!("Mozilla/5.0 ({os}) Gecko/20100101 Firefox/{version}"),
        BrowserFamily::Chromium | BrowserFamily::Webkit => {
            // chromium-based UA needs a Chrome version embedded;
            // caller supplies it via `version` param for simplicity.
            format!(
                "Mozilla/5.0 ({os}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{version} Safari/537.36"
            )
        }
        BrowserFamily::Gecko => format!("Gecko/{version}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv0_detection() {
        assert_eq!(detect_argv0("/usr/bin/firefox").unwrap().display, "Firefox");
        assert_eq!(
            detect_argv0("google-chrome").unwrap().family,
            BrowserFamily::Chromium
        );
        assert_eq!(detect_argv0("vivaldi-stable").unwrap().display, "Vivaldi");
        assert!(detect_argv0("emacs").is_none());
    }

    #[test]
    fn arg_translation() {
        let (out, notes) = translate_args(
            BrowserFamily::Firefox,
            &[
                "-new-window".into(),
                "https://x".into(),
                "-P".into(),
                "Work".into(),
            ],
        );
        assert!(out.contains(&"--new-window".to_string()));
        assert!(out.contains(&"https://x".to_string()));
        assert!(out.iter().any(|a| a.contains("--profile-directory")));
        assert_eq!(notes.len(), 2);
    }

    #[test]
    fn invocation_build() {
        let inv = build_invocation("firefox", &["https://example.com".into()], "/home/u").unwrap();
        assert_eq!(inv.browser.display, "Firefox");
        assert_eq!(inv.binary, "/usr/bin/firefox");
        assert!(inv.profile_dir.contains("firefox"));
        assert!(build_invocation("ls", &[], "/home/u").is_none());
    }

    #[test]
    fn user_agent_strings() {
        let ff = BROWSERS[0];
        let ua = user_agent(&ff, "128.0", "X11; Linux x86_64");
        assert!(ua.contains("Firefox/128.0"));
        let ch = BROWSERS[1];
        let ua2 = user_agent(&ch, "120.0", "X11; Linux x86_64");
        assert!(ua2.contains("Chrome/120.0"));
    }
}
