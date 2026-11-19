use super::AvatarError;
use reqwest::Url;
use std::net::{IpAddr, SocketAddr};

pub(super) fn source_url(source: &str) -> Result<Url, AvatarError> {
    if source.len() > 2048 || source.contains(['\r', '\n', '\0']) {
        return Err(AvatarError::InvalidUrl);
    }
    let url = Url::parse(source).map_err(|_| AvatarError::InvalidUrl)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err(AvatarError::InvalidUrl);
    }
    let host = url.host_str().ok_or(AvatarError::InvalidUrl)?;
    // Literal/numeric aliases and local search names do not belong to avatar CDN URLs.
    if host.parse::<IpAddr>().is_ok()
        || host.contains(':')
        || !host.contains('.')
        || host.ends_with('.')
        || [".localhost", ".local", ".internal", ".test", ".invalid"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
    {
        return Err(AvatarError::BlockedAddress);
    }
    Ok(url)
}
pub(super) fn public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168)
                || (a == 192 && b == 0)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && (b == 18 || b == 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            let octets = ip.octets();
            // Conservative global-unicast policy. Excludes mapped/NAT64/ULA/link-local,
            // 2001 protocol assignments+documentation, 6to4 and 3fff documentation space.
            octets[0] & 0xe0 == 0x20
                && !(octets[0] == 0x20
                    && octets[1] == 0x01
                    && (octets[2] < 2 || (octets[2] == 0x0d && octets[3] == 0xb8)))
                && !(octets[0] == 0x20 && octets[1] == 0x02)
                && !(octets[0] == 0x3f && octets[1] == 0xff && octets[2] & 0xf0 == 0)
        }
    }
}
pub(super) fn checked_addresses(
    addresses: Vec<SocketAddr>,
) -> Result<Vec<SocketAddr>, AvatarError> {
    if addresses.is_empty()
        || addresses.len() > 32
        || addresses
            .iter()
            .any(|a| a.port() != 443 || !public_address(a.ip()))
    {
        return Err(AvatarError::BlockedAddress);
    }
    Ok(addresses)
}
