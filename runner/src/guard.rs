//! `--only-local`: the tests do not reach databases nor services of other computers. Only what the tests do is looked at: what
//! the program itself does is a matter of the firewall of Windows.

fn is_local_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let h = h.strip_prefix("tcp:").unwrap_or(&h);
    if h == "::1" || h == "[::1]" {
        return true;
    }
    // server\instance and server,port
    let h = h.split(['\\', ',']).next().unwrap_or("").trim();
    matches!(h, "localhost" | "127.0.0.1" | "." | "(local)" | "[::1]")
}

pub fn check_url(url: &str) -> Result<(), String> {
    let rest = url.split_once("://").map_or(url, |u| u.1);
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    let host = if authority.starts_with('[') { authority.split_inclusive(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") };
    if authority.contains('@') || !is_local_host(host) { Err(format!("blocked: {url} is not on this computer")) } else { Ok(()) }
}

/// A connection string without a server, or whose server is not this computer, is rejected.
pub fn check_connection(text: &str) -> Result<(), String> {
    let mut found = false;
    for (key, value) in text.split(';').filter_map(|p| p.split_once('=')) {
        let key = key.trim().to_ascii_lowercase();
        let server = ["data source", "server", "address", "addr", "network address", "failover partner", "failover_partner"].contains(&key.as_str());
        if server {
            if !is_local_host(value.trim().trim_matches(['"', '\''])) {
                return Err(format!("blocked: the connection points to '{}', not to this computer", value.trim()));
            }
            found = true;
        } else if ["dsn", "filedsn", "file name", "remote server", "remote provider", "location"].contains(&key.as_str()) {
            return Err(format!("blocked: connection with '{key}'"));
        }
    }
    if found { Ok(()) } else { Err("blocked: the connection does not say to which server it goes".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_local() {
        for ok in ["localhost", "LOCALHOST,1433", "127.0.0.1", ".\\SQLEXPRESS", "(local)", "tcp:localhost,1433"] {
            assert!(is_local_host(ok), "{ok}");
        }
        for no in ["", "db.example.com", "localhost.example.com", "10.0.0.5", "DBSERVER01"] {
            assert!(!is_local_host(no), "{no}");
        }
    }

    #[test]
    fn connections_must_name_a_local_server() {
        assert!(check_connection("Provider=SQLOLEDB.1;Data Source=localhost;Initial Catalog=X").is_ok());
        assert!(check_connection("Provider=SQLOLEDB.1;Data Source=db.example.com").is_err());
        assert!(check_connection("Data Source=localhost;Server=db.example.com").is_err());
        assert!(check_connection("Provider=SQLOLEDB.1;Initial Catalog=X").is_err());
        assert!(check_connection("DSN=prod").is_err());
    }

    #[test]
    fn addresses_of_this_computer() {
        for ok in ["http://localhost:9002/__admin?x=1", "https://127.0.0.1", "http://[::1]:80/a"] {
            assert!(check_url(ok).is_ok(), "{ok}");
        }
        for no in ["http://localhost:80@evil.example/", "http://example.com/", "http://localhost.example.com", ""] {
            assert!(check_url(no).is_err(), "{no}");
        }
    }
}
