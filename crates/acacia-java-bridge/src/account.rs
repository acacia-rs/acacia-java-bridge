//! Bedrock accounts through acacia-auth: device-code sign-in, then cached tokens refreshed as needed.

use std::sync::Arc;

use acacia_bot::client::{
    ClientBuilder,
    auth::{Account, AuthClient, AuthConfig, FileTokenCache},
};
use anyhow::Context;

use crate::{args::AccountRef, events};

/// `client` logging in as the account, signed in first when it has no tokens or they can no longer be refreshed.
pub async fn online(client: ClientBuilder, account: &AccountRef) -> anyhow::Result<ClientBuilder> {
    let account = open(account)?;
    if !account.is_signed_in().await? {
        sign_in(&account).await?;
    }
    let (key, credentials) = match account.login_credentials().await {
        Err(e) if e.requires_user_action() => {
            tracing::info!(error = %e, "signing in again");
            sign_in(&account).await?;
            account.login_credentials().await?
        }
        result => result?,
    };
    events::signed_in(&credentials.display_name, &credentials.xuid);
    Ok(client.online(credentials, key))
}

/// Signs the account in (if it isn't) and reports its gamertag, without joining anything.
pub async fn sign_in_only(account: &AccountRef) -> anyhow::Result<()> {
    let account = open(account)?;
    if !account.is_signed_in().await? {
        sign_in(&account).await?;
    }
    let (_, credentials) = account.login_credentials().await?;
    events::signed_in(&credentials.display_name, &credentials.xuid);
    Ok(())
}

fn open(account: &AccountRef) -> anyhow::Result<Account> {
    let cache = FileTokenCache::new(&account.tokens).with_context(|| format!("token dir {}", account.tokens.display()))?;
    Ok(Account::new(Arc::new(AuthClient::new(AuthConfig::default())?), Arc::new(cache), account.id.clone()))
}

async fn sign_in(account: &Account) -> anyhow::Result<()> {
    account.sign_in(|p| events::device_code(&p.verification_uri, &p.user_code, p.expires_in)).await?;
    Ok(())
}
