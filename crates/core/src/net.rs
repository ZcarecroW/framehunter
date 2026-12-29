//! The only door to the internet: a few fixed GitHub hosts, HTTPS, a size limit for everything. Requests carry the name
//! of the program and nothing about the user.

use std::time::Duration;

use reqwest::{Client, Url};
use serde::de::DeserializeOwned;

use crate::{Error, Result};

const HOSTS: [&str; 5] = [
    "api.github.com",
    "github.com",
    "raw.githubusercontent.com",
    // Where GitHub sends downloads of releases
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const TEXT: u64 = 4 << 20;

#[derive(Debug, Clone)]
pub struct Net {
    client: Client,
    hosts: &'static [&'static str],
    #[cfg(test)]
    plain: bool,
}

impl Net {
    pub fn new() -> Result<Self> {
        Self::with(&HOSTS)
    }

    fn with(hosts: &'static [&'static str]) -> Result<Self> {
        let redirect = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if is_allowed(attempt.url(), hosts) || cfg!(test) {
                attempt.follow()
            } else {
                attempt.error("a redirect to a host that is not allowed")
            }
        });
        let client = Client::builder()
            .tls_backend_native()
            .user_agent(concat!("FrameHunter/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .redirect(redirect)
            .build()
            .map_err(offline)?;
        Ok(Self {
            client,
            hosts,
            #[cfg(test)]
            plain: false,
        })
    }

    /// Whether this address may be loaded at all.
    pub fn allows(&self, url: &str) -> bool {
        Url::parse(url).is_ok_and(|url| self.is_allowed(&url))
    }

    fn is_allowed(&self, url: &Url) -> bool {
        #[cfg(test)]
        if self.plain {
            return url.host_str() == Some("127.0.0.1");
        }
        is_allowed(url, self.hosts)
    }

    pub async fn text(&self, url: &str) -> Result<Vec<u8>> {
        self.download(url, TEXT, |_, _| ()).await
    }

    pub async fn json<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        let data = self.text(url).await?;
        serde_json::from_slice(&data).map_err(|e| Error::Invalid(format!("{url}: {e}")))
    }

    /// `progress` gets the bytes so far and, if the server says so, all of them.
    pub async fn download(
        &self,
        url: &str,
        limit: u64,
        mut progress: impl FnMut(u64, Option<u64>),
    ) -> Result<Vec<u8>> {
        let address = Url::parse(url).map_err(|e| Error::Invalid(format!("{url}: {e}")))?;
        if !self.is_allowed(&address) {
            return Err(Error::NotAllowed(format!("loading {url}")));
        }
        let mut answer = self.client.get(address).send().await.map_err(offline)?;
        if !answer.status().is_success() {
            return Err(Error::Server { status: answer.status().as_u16(), url: url.into() });
        }
        let total = answer.content_length();
        let too_large = || Error::Invalid(format!("{url} is larger than {limit} bytes"));
        if total.is_some_and(|total| total > limit) {
            return Err(too_large());
        }
        let mut data = Vec::new();
        while let Some(part) = answer.chunk().await.map_err(offline)? {
            data.extend_from_slice(&part);
            if data.len() as u64 > limit {
                return Err(too_large());
            }
            progress(data.len() as u64, total);
        }
        Ok(data)
    }
}

fn is_allowed(url: &Url, hosts: &[&str]) -> bool {
    let plain = url.username().is_empty() && url.password().is_none() && url.port().is_none();
    url.scheme() == "https" && plain && url.host_str().is_some_and(|host| hosts.contains(&host))
}

fn offline(error: reqwest::Error) -> Error {
    // Without the address: it may be long and is known to the caller
    Error::Offline(error.without_url().to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Read, Write};

    use super::*;

    /// Answers every request with the next of these texts, each a complete HTTP answer.
    pub fn serve(answers: Vec<String>) -> (Net, String) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut request = [0; 2048];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (Net { plain: true, ..Net::new().unwrap() }, address)
    }

    pub fn answer(status: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    pub fn wait<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(future)
    }

    #[test]
    fn only_a_few_hosts_and_only_https() {
        let net = Net::new().unwrap();
        for good in [
            "https://api.github.com/repos/a/b",
            "https://github.com/a/b/releases/download/v1/x.zip",
            "https://raw.githubusercontent.com/a/b/main/x.toml",
        ] {
            assert!(net.allows(good), "{good}");
        }
        for bad in [
            "http://github.com/a",
            "https://github.com.evil.example/a",
            "https://github.com@evil.example/a",
            "https://user@github.com/a",
            "https://github.com:8443/a",
            "https://gist.github.com/a",
            "file:///C:/Windows/win.ini",
            "https://127.0.0.1/a",
            "",
        ] {
            assert!(!net.allows(bad), "{bad}");
        }
        assert!(matches!(wait(net.text("http://github.com/a")), Err(Error::NotAllowed(_))));
    }

    #[test]
    #[ignore = "needs the internet"]
    fn loads_from_github() {
        let net = Net::new().unwrap();
        let licence = "https://github.com/ZcarecroW/framehunter/raw/refs/heads/main/LICENSE";
        let text = wait(net.text(licence)).unwrap();
        assert!(
            String::from_utf8_lossy(&text).contains("MIT License"),
            "follows the redirect to the raw file"
        );
    }

    #[test]
    fn stops_at_the_limit_and_reports_errors() {
        let endless = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_owned() + &"x".repeat(5000);
        let (net, url) = serve(vec![
            answer("200 OK", "hello"),
            answer("200 OK", &"x".repeat(5000)),
            endless,
            answer("404 Not Found", ""),
        ]);
        let mut seen = 0;
        assert_eq!(wait(net.download(&url, 100, |now, _| seen = now)).unwrap(), b"hello");
        assert_eq!(seen, 5);
        assert!(matches!(wait(net.download(&url, 100, |_, _| ())), Err(Error::Invalid(_))), "announced");
        assert!(matches!(wait(net.download(&url, 100, |_, _| ())), Err(Error::Invalid(_))), "not announced");
        assert!(matches!(wait(net.text(&url)), Err(Error::Server { status: 404, .. })));
        assert!(matches!(wait(net.text("http://127.0.0.1:1/")), Err(Error::Offline(_))));
    }
}
