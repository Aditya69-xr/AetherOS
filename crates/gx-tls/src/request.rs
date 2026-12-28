use alloc::{format, string::String};
#[path = "../../gx-parser/src/policy.rs"]
mod policy;
#[derive(Clone)]
pub struct Site {
    pub host: String,
    pub path: String,
    pub mime: &'static str,
}
impl Site {
    pub fn parse(url: &str) -> Option<Self> {
        let (host, path) = policy::validate(url)?;
        if host != "www.youtube.com" {
            return Some(Self {
                host: host.into(),
                path: if path.is_empty() {
                    "/".into()
                } else {
                    path.into()
                },
                mime: "text/html, text/plain",
            });
        }
        let id = path.strip_prefix("/embed/")?;
        Some(Self {
            host: "www.youtube.com".into(),
            mime: "application/json",
            path: format!(
                "/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}&format=json"
            ),
        })
    }
    pub fn dns(&self, google: bool) -> Self {
        if google {
            return Self {
                host: "dns.google".into(),
                path: format!("/resolve?name={}&type=A", self.host),
                mime: "application/json",
            };
        }
        Self {
            host: "cloudflare-dns.com".into(),
            path: format!("/dns-query?name={}&type=A", self.host),
            mime: "application/dns-json",
        }
    }
    pub fn request(&self) -> String {
        format!("GET {} HTTP/1.1\r\nHost: {}\r\nAccept: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",self.path,self.host,self.mime)
    }
}
