//! Public address and ISP. This is the only feature that talks to a third
//! party (ipwho.is), so the UI runs it only after the user asks for it.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use serde::{Deserialize, Serialize};

const URL: &str = "https://ipwho.is/";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicIp {
    ipv4: Option<String>,
    ipv6: Option<String>,
    isp: Option<String>,
    country: Option<String>,
    flag: Option<String>,
}

#[derive(Deserialize)]
struct Response {
    success: bool,
    ip: Option<String>,
    country: Option<String>,
    flag: Option<Flag>,
    connection: Option<Connection>,
}

#[derive(Deserialize)]
struct Flag {
    emoji: Option<String>,
}

#[derive(Deserialize)]
struct Connection {
    isp: Option<String>,
}

pub async fn lookup() -> Result<PublicIp, String> {
    // Binding the local side to one family makes the service see that family.
    let (v4, v6) = tokio::join!(
        query(Ipv4Addr::UNSPECIFIED.into()),
        query(Ipv6Addr::UNSPECIFIED.into()),
    );
    let ipv4 = v4.as_ref().ok().and_then(|r| r.ip.clone());
    let ipv6 = v6.as_ref().ok().and_then(|r| r.ip.clone());
    let details = v4.or(v6)?;
    Ok(PublicIp {
        ipv4,
        ipv6,
        isp: details.connection.and_then(|c| c.isp),
        country: details.country,
        flag: details.flag.and_then(|f| f.emoji),
    })
}

async fn query(local: IpAddr) -> Result<Response, String> {
    let fetch = async {
        reqwest::Client::builder()
            .local_address(local)
            .timeout(Duration::from_secs(8))
            .build()?
            .get(URL)
            .send()
            .await?
            .error_for_status()?
            .json::<Response>()
            .await
    };
    let response = fetch.await.map_err(|e| format!("Public IP lookup failed: {e}"))?;
    if response.success {
        Ok(response)
    } else {
        Err("Public IP lookup was refused by ipwho.is".into())
    }
}
