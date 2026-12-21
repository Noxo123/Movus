use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Client ID Microsoft manquant. Configure MOVUS_MICROSOFT_CLIENT_ID.")]
    MissingClientId,
    #[error("Requête Microsoft : {0}")] Network(#[from] reqwest::Error),
    #[error("Authentification refusée : {0}")] Rejected(String),
    #[error("Le compte ne possède pas Minecraft Java Edition ou le profil est indisponible.")]
    NoMinecraftProfile,
    #[error("Réponse Microsoft invalide : {0}")] Invalid(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MinecraftAccount {
    pub id: String,
    pub name: String,
    pub access_token: String,
    pub refresh_token: String,
}

pub async fn begin_device_login(client_id: &str) -> Result<DeviceCode, AuthError> {
    if client_id.trim().is_empty() { return Err(AuthError::MissingClientId); }
    let response = reqwest::Client::new()
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[("client_id", client_id), ("scope", "XboxLive.signin offline_access")])
        .send().await?.error_for_status()?;
    Ok(response.json().await?)
}

pub async fn finish_device_login(client_id: &str, device: &DeviceCode) -> Result<MinecraftAccount, AuthError> {
    let client = reqwest::Client::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(device.expires_in);
    let mut interval = device.interval.max(5);
    let (access, refresh) = loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(AuthError::Rejected("Code de connexion expiré.".into()));
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;
        let response = client.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", device.device_code.as_str()),
            ]).send().await?;
        let body: Value = response.json().await?;
        if let (Some(access), Some(refresh)) = (
            body.get("access_token").and_then(Value::as_str),
            body.get("refresh_token").and_then(Value::as_str)
        ) { break (access.to_owned(), refresh.to_owned()); }
        match body.get("error").and_then(Value::as_str).unwrap_or("unknown") {
            "authorization_pending" => continue,
            "slow_down" => { interval += 5; continue; }
            "authorization_declined" => return Err(AuthError::Rejected("Connexion refusée par l'utilisateur.".into())),
            "expired_token" => return Err(AuthError::Rejected("Code de connexion expiré.".into())),
            other => return Err(AuthError::Rejected(body.get("error_description").and_then(Value::as_str).unwrap_or(other).to_owned())),
        }
    };
    exchange_microsoft_token(&client, &access, refresh).await
}

pub async fn refresh_minecraft_session(client_id: &str, refresh_token: &str) -> Result<MinecraftAccount, AuthError> {
    let client = reqwest::Client::new();
    let response = client.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
            ("scope", "XboxLive.signin offline_access"),
        ]).send().await?;
    let body: Value = response.json().await?;
    let access = body.get("access_token").and_then(Value::as_str)
        .ok_or_else(|| AuthError::Rejected(body.get("error_description").and_then(Value::as_str).unwrap_or("Impossible de renouveler la session Microsoft.").to_owned()))?;
    let refresh = body.get("refresh_token").and_then(Value::as_str).unwrap_or(refresh_token).to_owned();
    exchange_microsoft_token(&client, access, refresh).await
}

async fn exchange_microsoft_token(client: &reqwest::Client, microsoft_token: &str, refresh_token: String) -> Result<MinecraftAccount, AuthError> {
    let xbox: Value = client.post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&json!({
            "Properties": {"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={microsoft_token}")},
            "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"
        })).send().await?.error_for_status()?.json().await?;
    let xbox_token = required_string(&xbox, "Token")?;
    let user_hash = xbox.pointer("/DisplayClaims/xui/0/uhs").and_then(Value::as_str)
        .ok_or_else(|| AuthError::Invalid("Xbox user hash absent".into()))?;
    let xsts: Value = client.post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&json!({
            "Properties":{"SandboxId":"RETAIL","UserTokens":[xbox_token]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"
        })).send().await?.error_for_status()?.json().await?;
    let xsts_token = required_string(&xsts, "Token")?;
    let xsts_hash = xsts.pointer("/DisplayClaims/xui/0/uhs").and_then(Value::as_str).unwrap_or(user_hash);
    let minecraft: Value = client.post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({"identityToken":format!("XBL3.0 x={xsts_hash};{xsts_token}")}))
        .send().await?.error_for_status()?.json().await?;
    let access_token = required_string(&minecraft, "access_token")?;
    let profile_response = client.get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&access_token).send().await?;
    if profile_response.status() == reqwest::StatusCode::NOT_FOUND { return Err(AuthError::NoMinecraftProfile); }
    let profile: Value = profile_response.error_for_status()?.json().await?;
    Ok(MinecraftAccount {
        id: required_string(&profile, "id")?,
        name: required_string(&profile, "name")?,
        access_token,
        refresh_token,
    })
}

fn required_string(value: &Value, key: &str) -> Result<String, AuthError> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
        .ok_or_else(|| AuthError::Invalid(format!("Champ {key} absent")))
}
