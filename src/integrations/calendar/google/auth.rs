use oauth2::{
    basic::BasicClient, AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    EndpointNotSet, EndpointSet, PkceCodeChallenge, RedirectUrl, RefreshToken, Scope,
    TokenResponse, TokenUrl,
};
use reqwest::{Client, Url};
use serde::Deserialize;
use std::time::{Duration, Instant};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    time::timeout,
};

type OAuth = BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

fn credentials() -> Option<(String, String)> {
    let id = std::env::var("GOOGLE_CLIENT_ID")
        .ok()
        .or_else(|| option_env!("GOOGLE_CLIENT_ID").map(str::to_owned))?;
    let secret = std::env::var("GOOGLE_CLIENT_SECRET")
        .ok()
        .or_else(|| option_env!("GOOGLE_CLIENT_SECRET").map(str::to_owned))?;
    (!id.trim().is_empty() && !secret.trim().is_empty()).then_some((id, secret))
}
pub fn configured() -> bool {
    credentials().is_some()
}

fn oauth() -> Result<OAuth, String> {
    let (id, secret) =
        credentials().ok_or("Configure a Google desktop OAuth client before signing in.")?;
    Ok(BasicClient::new(ClientId::new(id))
        .set_client_secret(ClientSecret::new(secret))
        .set_auth_type(AuthType::RequestBody)
        .set_auth_uri(
            AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".into())
                .map_err(|e| e.to_string())?,
        )
        .set_token_uri(
            TokenUrl::new("https://oauth2.googleapis.com/token".into())
                .map_err(|e| e.to_string())?,
        ))
}

async fn callback(listener: TcpListener, state: &str) -> Result<String, String> {
    loop {
        let (mut socket, _) = listener
            .accept()
            .await
            .map_err(|_| "Cannot accept Google sign-in.")?;
        let mut line = String::new();
        if !matches!(
            timeout(
                Duration::from_secs(3),
                BufReader::new((&mut socket).take(8192)).read_line(&mut line)
            )
            .await,
            Ok(Ok(_))
        ) {
            continue;
        }
        let Some(path) = line
            .strip_prefix("GET ")
            .and_then(|l| l.split_whitespace().next())
            .filter(|p| p.starts_with("/?"))
        else {
            continue;
        };
        let Ok(url) = Url::parse(&format!("http://127.0.0.1{path}")) else {
            continue;
        };
        let param = |name: &str| {
            url.query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned())
        };
        if param("state").as_deref() != Some(state) {
            continue;
        }
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to Launchpad to finish connecting.").await.map_err(|_|"Google callback closed.")?;
        return param("code").ok_or_else(|| "Google sign-in was cancelled or denied.".into());
    }
}

#[derive(Deserialize)]
pub struct Identity {
    pub sub: String,
    pub email: String,
}
pub struct Session {
    pub sub: String,
    pub access: String,
    expires: Instant,
}
impl Session {
    pub fn valid(&self, sub: &str) -> bool {
        self.sub == sub && Instant::now() < self.expires
    }
}
fn session(sub: String, access: String, ttl: Option<Duration>) -> Session {
    Session {
        sub,
        access,
        expires: Instant::now()
            + ttl
                .unwrap_or(Duration::from_secs(300))
                .saturating_sub(Duration::from_secs(60)),
    }
}

fn entry(sub: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("local.lusyo.allinone.google", sub)
        .map_err(|_| "System credential store is unavailable.".into())
}
pub fn forget(sub: &str) -> Result<(), String> {
    match entry(sub)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => {
            Err("Cannot remove the Google credential. Unlock the system credential store.".into())
        }
    }
}

async fn identity(
    client: &Client,
    access: &str,
    expected: Option<&str>,
) -> Result<Identity, String> {
    // Resolve the subject directly with Google's authenticated UserInfo endpoint.
    let user: Identity = client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(access)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Cannot verify the Google account.")?
        .json()
        .await
        .map_err(|_| "Google returned an invalid identity.")?;
    if user.sub.is_empty() || expected.is_some_and(|s| s != user.sub) {
        return Err(
            "Reconnect the original Google account or remove its local calendar data first.".into(),
        );
    }
    Ok(user)
}

pub async fn connect(
    client: &Client,
    expected: Option<&str>,
) -> Result<(Identity, Session), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| "Cannot listen for Google sign-in.")?;
    let redirect = format!(
        "http://{}/",
        listener.local_addr().map_err(|e| e.to_string())?
    );
    let oauth = oauth()?.set_redirect_uri(RedirectUrl::new(redirect).map_err(|e| e.to_string())?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state) = oauth
        .authorize_url(CsrfToken::new_random)
        .add_scopes(
            [
                "openid",
                "email",
                "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
                "https://www.googleapis.com/auth/calendar.events",
            ]
            .map(|s| Scope::new(s.into())),
        )
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent select_account")
        .set_pkce_challenge(challenge)
        .url();
    webbrowser::open(url.as_str()).map_err(|_| "Could not open the system browser.")?;
    let code = timeout(Duration::from_secs(180), callback(listener, state.secret()))
        .await
        .map_err(|_| "Sign-in expired. Try again.")??;
    let token = oauth
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request_async(client)
        .await
        .map_err(|_| "Google could not finish sign-in. Check your desktop client configuration.")?;
    let access = token.access_token().secret();
    let user = identity(client, access, expected).await?;
    entry(&user.sub)?
        .set_password(
            token
                .refresh_token()
                .ok_or("Google did not grant offline access.")?
                .secret(),
        )
        .map_err(|_| "Cannot save Google access. Unlock the system credential store.")?;
    let session = session(user.sub.clone(), access.clone(), token.expires_in());
    Ok((user, session))
}

pub async fn renew(client: &Client, sub: &str) -> Result<Session, String> {
    let key = entry(sub)?;
    let refresh = RefreshToken::new(
        key.get_password()
            .map_err(|_| "Unlock the credential store or reconnect Google Calendar.")?,
    );
    let token = oauth()?
        .exchange_refresh_token(&refresh)
        .request_async(client)
        .await
        .map_err(|e| match e {
            oauth2::RequestTokenError::Request(_) => {
                "Cannot reach Google. Pending edits are saved."
            }
            _ => "Reconnect Google Calendar to continue syncing.",
        })?;
    identity(client, token.access_token().secret(), Some(sub)).await?;
    if let Some(next) = token.refresh_token() {
        key.set_password(next.secret())
            .map_err(|_| "Cannot update the Google credential.")?;
    }
    Ok(session(
        sub.to_owned(),
        token.access_token().secret().clone(),
        token.expires_in(),
    ))
}
