//! Google's side of sign-in (DESIGN.md §6.3): OpenID Connect's authorization code flow with PKCE.
//! The browser sends the player to Google and comes back with a code; this swaps the code for who
//! they are.

use std::fmt;

use openidconnect::core::{CoreClient, CoreErrorResponseType, CoreJsonWebKeySet};
use openidconnect::{
    AuthType, AuthorizationCode, ClientId, ClientSecret, EndpointNotSet, EndpointSet, HttpRequest,
    HttpResponse, IssuerUrl, PkceCodeVerifier, RedirectUrl, RequestTokenError, TokenResponse,
    TokenUrl,
};

use crate::config::GoogleConfig;

const ISSUER: &str = "https://accounts.google.com";

/// Who Google says signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The Google account's permanent ID. An email can change and be reused; this can't.
    pub sub: String,
    /// The account's email, if Google has verified it.
    pub email: Option<String>,
}

/// What the browser brought back from Google, and the secret it kept.
pub struct Code {
    pub code: String,
    pub verifier: String,
    pub redirect: RedirectUrl,
}

#[derive(Debug)]
pub enum GoogleError {
    /// Google refused the code: used, expired, or not this browser's.
    Refused,
    /// Google couldn't be reached, or its answer can't be used. The text is for the log.
    Unavailable(String),
}

impl GoogleError {
    fn unavailable(error: impl fmt::Display) -> Self {
        GoogleError::Unavailable(error.to_string())
    }
}

type OidcClient = CoreClient<
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointSet,
    EndpointNotSet,
>;

pub struct Google {
    oidc: OidcClient,
    http: reqwest::Client,
}

impl Google {
    /// `Err` if the token URL isn't one.
    pub fn new(config: &GoogleConfig) -> Result<Self, String> {
        let issuer = IssuerUrl::new(ISSUER.to_owned()).map_err(|e| e.to_string())?;
        let token_url = TokenUrl::new(config.token_url.clone()).map_err(|e| e.to_string())?;
        let id = ClientId::new(config.client_id.clone());
        let oidc = CoreClient::new(id, issuer, CoreJsonWebKeySet::new(vec![]))
            .set_client_secret(ClientSecret::new(config.client_secret.0.clone()))
            .set_auth_type(AuthType::RequestBody)
            .set_token_uri(token_url);
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("a TLS backend is compiled in");
        Ok(Google { oidc, http })
    }

    /// Swap `code` for the identity it stands for, at the time `now_ms`. There's no retry: a code
    /// is good for one use, so the player signs in again.
    pub async fn identify(&self, code: Code, now_ms: i64) -> Result<Identity, GoogleError> {
        let http = self.http.clone();
        let reply = self
            .oidc
            .exchange_code(AuthorizationCode::new(code.code))
            .set_pkce_verifier(PkceCodeVerifier::new(code.verifier))
            .set_redirect_uri(std::borrow::Cow::Owned(code.redirect))
            .request_async(&move |request| send(http.clone(), request))
            .await
            .map_err(|error| match error {
                RequestTokenError::ServerResponse(refusal)
                    if *refusal.error() == CoreErrorResponseType::InvalidGrant =>
                {
                    GoogleError::Refused
                }
                RequestTokenError::Request(e) => GoogleError::unavailable(e),
                other => GoogleError::unavailable(other),
            })?;
        let id_token = reply
            .id_token()
            .ok_or_else(|| GoogleError::unavailable("no ID token"))?;
        // The token came straight from Google over HTTPS, so its signature proves nothing more
        // (OpenID Connect Core §3.1.3.7, point 6). Its issuer, audience and expiry are checked.
        // PKCE ties the code to the browser that asked, which is what a nonce would do.
        let now = chrono::DateTime::from_timestamp_millis(now_ms)
            .ok_or_else(|| GoogleError::unavailable("the clock is out of range"))?;
        let verifier = self
            .oidc
            .id_token_verifier()
            .insecure_disable_signature_check()
            .set_time_fn(move || now);
        let claims = id_token
            .claims(&verifier, |_: Option<&openidconnect::Nonce>| Ok(()))
            .map_err(GoogleError::unavailable)?;
        let verified = claims.email_verified() == Some(true);
        Ok(Identity {
            sub: claims.subject().to_string(),
            email: claims
                .email()
                .filter(|_| verified)
                .map(|email| email.to_string()),
        })
    }
}

/// Perform one of the OpenID library's requests with our HTTP client.
async fn send(http: reqwest::Client, request: HttpRequest) -> Result<HttpResponse, reqwest::Error> {
    let reply = http.execute(request.try_into()?).await?;
    let mut response = HttpResponse::default();
    *response.status_mut() = reply.status();
    *response.headers_mut() = reply.headers().clone();
    *response.body_mut() = reply.bytes().await?.to_vec();
    Ok(response)
}
