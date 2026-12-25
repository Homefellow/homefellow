//! relay-check: proves a Homefellow iroh relay relays traffic and answers QUIC address discovery.
//!
//!     relay-check local    --relay URL [--n N]   two endpoints here, relayed only
//!     relay-check discover --relay URL           this machine's addresses, as the relay sees them
//!     relay-check serve    --relay URL           an echo endpoint; prints its id
//!     relay-check dial ID  --relay URL [--n N]   dial a `serve` elsewhere, relayed only
//!
//! The relay is the only one used, and no lookup service: dialing is by the relay's URL alone, as
//! a Homefellow invite does. Relayed-only clears the IP transports, so nothing can go direct.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, TransportAddr, endpoint::presets,
};

const ALPN: &[u8] = b"homefellow/relay-check/1";

struct Args {
    cmd: String,
    id: Option<String>,
    relay: RelayUrl,
    n: usize,
}

fn args() -> Result<Args> {
    parse(std::env::args().skip(1))
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args> {
    let cmd = it
        .next()
        .context("usage: relay-check local|discover|serve|dial ID --relay URL")?;
    let mut id = None;
    let mut relay = None;
    let mut n = 40;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--relay" => relay = Some(it.next().context("--relay URL")?.parse()?),
            "--n" => n = it.next().context("--n N")?.parse()?,
            other if id.is_none() && !other.starts_with("--") => id = Some(other.into()),
            other => bail!("unknown argument {other}"),
        }
    }
    Ok(Args {
        cmd,
        id,
        relay: relay.context("choose a relay with --relay https://your-host")?,
        n,
    })
}

async fn endpoint(relay: &RelayUrl, relayed_only: bool, accept: bool) -> Result<Endpoint> {
    let mut b =
        Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Custom(relay.clone().into()));
    if relayed_only {
        b = b.clear_ip_transports();
    }
    if accept {
        b = b.alpns(vec![ALPN.to_vec()]);
    }
    Ok(b.bind().await?)
}

/// Echo whatever each stream sends.
async fn serve_echo(ep: Endpoint) {
    while let Some(incoming) = ep.accept().await {
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 64];
                    while let Ok(Some(n)) = recv.read(&mut buf).await {
                        if send.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                    let _ = send.finish();
                });
            }
        });
    }
}

/// Dial by relay URL alone, then time `n` 32-byte round trips on one stream.
async fn dial(ep: &Endpoint, id: EndpointId, relay: &RelayUrl, n: usize) -> Result<()> {
    let addr = EndpointAddr::new(id).with_relay_url(relay.clone());
    let started = Instant::now();
    let conn = ep
        .connect(addr, ALPN)
        .await
        .context("connecting through the relay")?;
    let (mut send, mut recv) = conn.open_bi().await?;
    let msg = [7u8; 32];
    let mut buf = [0u8; 32];
    send.write_all(&msg).await?;
    recv.read_exact(&mut buf).await?;
    println!(
        "connected and first round trip: {} ms",
        started.elapsed().as_millis()
    );
    let mut rtts = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        send.write_all(&msg).await?;
        recv.read_exact(&mut buf).await?;
        rtts.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    rtts.sort_by(f64::total_cmp);
    let med = rtts[rtts.len() / 2];
    println!(
        "round trips through the relay: {n}, median {med:.1} ms, min {:.1}, max {:.1}",
        rtts[0],
        rtts[rtts.len() - 1]
    );
    let path = conn
        .paths()
        .iter()
        .find(|p| p.is_selected())
        .map(|p| if p.is_relay() { "relay" } else { "direct" })
        .unwrap_or("unknown");
    println!("selected path: {path}");
    if path != "relay" {
        bail!("expected the relay path, got {path}");
    }
    conn.close(0u32.into(), b"done");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let a = args()?;
    match a.cmd.as_str() {
        "local" => {
            let server = endpoint(&a.relay, true, true).await?;
            let client = endpoint(&a.relay, true, false).await?;
            tokio::time::timeout(Duration::from_secs(20), server.online())
                .await
                .context("server never reached the relay")?;
            let id = server.id();
            tokio::spawn(serve_echo(server.clone()));
            dial(&client, id, &a.relay, a.n).await?;
        }
        "discover" => {
            let ep = endpoint(&a.relay, false, false).await?;
            tokio::time::timeout(Duration::from_secs(20), ep.online())
                .await
                .context("never reached the relay")?;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let addr = ep.addr();
            let mut public = 0;
            for t in &addr.addrs {
                if let TransportAddr::Ip(s) = t {
                    let ip = s.ip();
                    let private = match ip {
                        std::net::IpAddr::V4(v4) => {
                            v4.is_private()
                                || v4.is_loopback()
                                || v4.is_link_local()
                                || v4.octets()[0] == 100
                        }
                        std::net::IpAddr::V6(v6) => {
                            v6.is_loopback()
                                || (v6.segments()[0] & 0xffc0) == 0xfe80
                                || (v6.segments()[0] & 0xfe00) == 0xfc00
                        }
                    };
                    if !private {
                        public += 1;
                    }
                    println!("  {} {s}", if private { "local " } else { "public" });
                }
            }
            println!("home relay: {:?}", addr.relay_urls().collect::<Vec<_>>());
            if public == 0 {
                bail!("no public address learned: QUIC address discovery didn't answer");
            }
            println!("QUIC address discovery answered: {public} public address(es) learned");
        }
        "serve" => {
            let ep = endpoint(&a.relay, true, true).await?;
            tokio::time::timeout(Duration::from_secs(20), ep.online())
                .await
                .context("never reached the relay")?;
            println!("{}", ep.id());
            serve_echo(ep).await;
        }
        "dial" => {
            let id: EndpointId = a.id.context("dial needs the server's id")?.parse()?;
            let ep = endpoint(&a.relay, true, false).await?;
            dial(&ep, id, &a.relay, a.n).await?;
        }
        other => bail!("unknown command {other}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_checks_need_an_explicit_destination() {
        for cmd in ["local", "discover", "serve", "dial"] {
            assert!(parse([cmd].into_iter().map(String::from)).is_err());
        }
        let args = parse(
            [
                "dial",
                "peer",
                "--n",
                "2",
                "--relay",
                "https://relay.example.org",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert_eq!(args.cmd, "dial");
        assert_eq!(args.id.as_deref(), Some("peer"));
        assert_eq!(args.n, 2);
        assert_eq!(args.relay, "https://relay.example.org".parse().unwrap());
    }
}
