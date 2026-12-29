use mt_web::config::{Config, SYSTEM_FILE};
use mt_web::store::{Customer, Device, Proto};
use mt_web::{api::App, auth, files, release, server, sim, sim::Sim, site, tls};
use serde_json::json;
use std::io::IsTerminal;
use std::net::{IpAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const USAGE: &str = "Usage: mt-web [COMMAND] [OPTIONS]

Commands:
  (none)          start the web page
  set-login       set the username and password of the web page
  new-cert        make a new self-signed certificate
  fingerprint     show the SHA-256 fingerprint of the web page's certificate
  install-update  install the update that was requested in the page (started by systemd as root)
  os-command      run the OS Update command that was requested in the page (started by systemd as root)
  port            show the port of the web page, also when it was chosen in the page
  use-cert CERT KEY  use your own certificate and key (PEM files) instead of the self-signed one.
                  Copies both into the data folder and sets them in the settings file

Options:
  --config FILE   settings file (default /etc/mt-web.conf when it exists)
  --data FOLDER   where devices, login and keys are kept (default data)
  --port NUMBER   port of the web page (default 8480)
  --demo          use simulated routers instead of your own devices
  --stdin         for set-login: read the username and the password as two lines";

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let (mut demo, mut stdin, mut command) = (false, false, None);
    let mut rest: Vec<String> = Vec::new();
    let (mut port, mut data, mut file) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value\n\n{USAGE}"));
        match a.as_str() {
            "--demo" => demo = true,
            "--stdin" => stdin = true,
            "--port" => port = Some(value()?.parse::<u16>().ok().filter(|p| *p > 0).ok_or("The port must be between 1 and 65535")?),
            "--data" => data = Some(PathBuf::from(value()?)),
            "--config" => file = Some(PathBuf::from(value()?)),
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            c if !c.starts_with('-') && command.is_none() => command = Some(a),
            c if !c.starts_with('-') => rest.push(a),
            _ => return Err(format!("Unknown option {a}\n\n{USAGE}")),
        }
    }
    let file = file.or_else(|| Some(PathBuf::from(SYSTEM_FILE)).filter(|f| f.exists() && !demo));
    let mut config = file.as_ref().map_or_else(|| Ok(Config::default()), |f| Config::read(f))?;
    if !rest.is_empty() && command.as_deref() != Some("use-cert") {
        return Err(format!("Unknown option {}\n\n{USAGE}", rest[0]));
    }
    let fixed = port.is_some();
    config.port = port.unwrap_or(config.port);
    config.data = data.unwrap_or(config.data);
    if demo {
        // The demo has its own folder and starts fresh, so it never touches the real device list.
        config.data = config.data.join("demo");
        // Simulated routers write files at once.
        let soon = std::time::Duration::from_millis(250);
        let l = &mut config.limits;
        (l.file_poll, l.download_poll, l.restart_poll) = (soon, soon, soon * 2);
        config.newest.clear();
        // `queue.json` stays, so that a demo stopped during an update shows what a real restart would show.
        // The demo routers keep their IDs, and nothing of that queue is continued.
        for f in ["devices.json", "auth.json", "log.jsonl", "state.json", "site.json", "timers.json", "timer-log.json"] {
            let _ = std::fs::remove_file(config.data.join(f));
        }
        let _ = std::fs::remove_dir_all(config.data.join("backups"));
    }
    match command.as_deref() {
        None => files::as_owner(&config.data.clone(), || start(config, demo || fixed, demo)),
        Some("set-login") => files::as_owner(&config.data, || set_login(&config.data, stdin)),
        Some("new-cert") => files::as_owner(&config.data, || {
            tls::new_cert(&config)?;
            println!("New certificate made. Restart the web page to use it. Its SHA-256 fingerprint is\n{}", tls::load(&config)?.1);
            if config.cert.is_some() {
                println!("The settings file names your own certificate, so that one stays in use.");
            }
            Ok(())
        }),
        Some("use-cert") => {
            let [cert, key] = &rest[..] else { return Err(format!("use-cert needs two files: the certificate and the key\n\n{USAGE}")) };
            if demo {
                return Err("use-cert does not work with --demo".into());
            }
            let Some(settings) = file else {
                return Err(format!("There is no settings file {SYSTEM_FILE}. Name one with --config FILE"));
            };
            let print = tls::use_cert(&config, &settings, Path::new(cert), Path::new(key))?;
            if files::as_owner(&config.data, || site::forget(&config.data))? {
                println!("It replaces the certificate that was chosen in the web page.");
            }
            println!("Your certificate and key were copied to {} and set in {}.", config.data.join("tls").display(), settings.display());
            println!("Its SHA-256 fingerprint is\n{print}");
            println!("Restart the web page to use it:\n  sudo systemctl restart mt-web");
            println!("To renew it later, run use-cert again with the new files.");
            Ok(())
        }
        Some("install-update") => release::install(&config.release),
        Some("os-command") => mt_web::os::helper(&config.release),
        Some("port") => files::as_owner(&config.data, || {
            println!("{}", if fixed { config.port } else { site::start_port(&config) });
            Ok(())
        }),
        Some("fingerprint") => files::as_owner(&config.data, || {
            println!("{}", tls::load(&config)?.1);
            Ok(())
        }),
        Some(c) => Err(format!("Unknown command {c}\n\n{USAGE}")),
    }
}

fn set_login(data: &Path, stdin: bool) -> Result<(), String> {
    let line = || -> Result<String, String> {
        let mut s = String::new();
        std::io::stdin().read_line(&mut s).map_err(|e| e.to_string())?;
        Ok(s.trim_end_matches(['\r', '\n']).to_string())
    };
    let (user, password) = if stdin {
        (line()?, line()?)
    } else {
        if !std::io::stdin().is_terminal() {
            return Err("Run this in a terminal, or use --stdin".into());
        }
        println!("Choose the login of the web page.");
        eprint!("Username: ");
        let user = line()?.trim().to_string();
        let ask = |text: &str| rpassword::prompt_password(text).map_err(|e| e.to_string());
        let password = ask("Password (at least 12 characters, not shown): ")?;
        if ask("The same password again: ")? != password {
            return Err("The passwords are not the same. Nothing was changed".into());
        }
        (user, password)
    };
    let others = auth::set_login(data, &user, &password)?;
    println!("Login saved. Whoever was logged in with it has to log in again.");
    if !others.is_empty() {
        println!("These users were added in the page and can still log in: {}", others.join(", "));
    }
    println!("If this was the first login, restart the web page so that other computers can open it.");
    Ok(())
}

/// `fixed`: the port was given on the command line, so one that was chosen in the page does not count.
fn start(mut config: Config, fixed: bool, demo: bool) -> Result<(), String> {
    files::private_dir(&config.data)?;
    let mut note = String::new();
    if demo {
        let password: String = files::random::<12>().iter().map(|b| char::from(b"abcdefghijkmnpqrstuvwxyz23456789"[*b as usize % 32])).collect();
        auth::set_login(&config.data, "demo", &password)?;
        note = format!("DEMO with simulated routers.\nUsername: demo\nPassword: {password}\n");
    }
    let login = auth::has_login(&config.data)?;
    if demo || !login {
        config.listen = IpAddr::from([127, 0, 0, 1]);
    }
    let (tls, print) = tls::load(&config)?;
    let (ip, wanted) = (config.listen, if fixed { config.port } else { site::start_port(&config) });
    let open = |port: u16| {
        TcpListener::bind((ip, port)).map_err(|e| format!("Cannot use port {port} on {ip}: {e}\nIs the program already running? Try --port 8481"))
    };
    let (listener, port) = match open(wanted) {
        Err(e) if wanted != config.port => {
            eprintln!("{e}\nThis port was chosen in the web page. Using port {} of the settings instead.", config.port);
            (open(config.port)?, config.port)
        }
        l => (l?, wanted),
    };
    config.settings_port = Some(config.port);
    config.port = port;
    let app = App::new(&config, demo)?;
    if demo {
        add_demo(&app)?;
    }
    let shown = match ip {
        ip if ip.is_unspecified() => mt_web::config::own_address().unwrap_or([127, 0, 0, 1].into()),
        ip => ip,
    };
    println!("{note}MikroTik Web Overseer: https://{}", std::net::SocketAddr::new(shown, port));
    println!("SHA-256 fingerprint of its certificate: {print}");
    if !login {
        println!("\nNo login has been set, so only this computer can open the page, and it shows no data.");
        println!("Stop the program, run: mt-web set-login   and start it again.");
    }
    println!("Press Ctrl+C to stop.");
    let app = Arc::new(app);
    App::watch(&app);
    server::run(app, listener, tls);
    Ok(())
}

/// Five invented routers of three invented clients. The last one does not answer.
fn add_demo(app: &App) -> Result<(), String> {
    for (id, name) in [("c1", "Example Bakery"), ("c2", "Example Garage"), ("c3", "Example Hotel")] {
        app.add_client(Customer { id: id.into(), name: name.into() })?;
    }
    let routers = [
        ("Office", "c1", "Town", "WireGuard", Some((false, false)), Proto::Https),
        ("Branch", "c1", "Harbour", "Public IP or Cloud address", Some((true, false)), Proto::ApiSsl),
        ("Workshop", "c2", "Town", "WireGuard", Some((false, true)), Proto::Api),
        ("Reception", "c3", "Lake", "Public IP or Cloud address", Some((true, true)), Proto::ApiSsl),
        ("Pool house", "c3", "Lake", "LAN", None, Proto::Https),
    ];
    for (i, (name, client, location, label, kind, proto)) in routers.into_iter().enumerate() {
        let sim = kind.map(|(branch, v6)| Sim::open(branch, v6, proto));
        if let Some(s) = &sim {
            let mut menus = s.menus.lock().unwrap();
            menus.get_mut("system/identity").unwrap()["name"] = name.into();
            // The two routers reached by "Public IP or Cloud address" have IP Cloud on.
            // Invented names and documentation addresses (RFC 5737), never real ones.
            if let Some(n) = ["Branch", "Reception"].iter().position(|r| *r == name) {
                let cloud = menus.get_mut("ip/cloud").unwrap();
                cloud["ddns-enabled"] = "yes".into();
                cloud["dns-name"] = format!("demo{:04x}.sn.mynetname.net", 0xb7a1 + n).into();
                cloud["public-address"] = format!("203.0.113.{}", 24 + n * 33).into();
                // WinBox is open on both: on Branch to an address list, on Reception to everybody.
                for w in menus.get_mut("ip/service").unwrap().as_array_mut().unwrap().iter_mut().filter(|x| x["name"] == "winbox") {
                    for k in ["address", "available-from"] {
                        if w.get(k).is_some() {
                            w[k] = "".into();
                        }
                    }
                }
                let mut rule = json!({".id": "*3E8", "chain": "input", "action": "accept", "protocol": "tcp", "dst-port": "8291", "comment": "WinBox from outside",
                    "log": "false", "bytes": "88120", "packets": "934", "disabled": "false", "dynamic": "false", "invalid": "false"});
                if n == 0 {
                    rule["src-address-list"] = "admins".into();
                }
                menus.get_mut("ip/firewall/filter").unwrap().as_array_mut().unwrap().insert(3, rule);
            }
        }
        app.add_device(Device {
            id: format!("demo{}", i + 1),
            name: name.into(),
            client: client.into(),
            location: location.into(),
            kind: ["router", "ap", "router", "ap", "switch"][i].into(),
            label: label.into(),
            host: "127.0.0.1".into(),
            port: sim.as_ref().map_or(1, |s| s.port),
            proto,
            user: sim::USER.into(),
            password: sim::PASSWORD.into(),
            fingerprint: sim.and_then(|s| s.fingerprint.clone()),
        })?;
    }
    Ok(())
}
