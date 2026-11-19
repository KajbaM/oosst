## Context

- `network::lan_hosts` returns a `BTreeSet<String>` of `host:port`. The set sorts as text, so `172.17.0.1` comes before `192.168.100.9`.
- The guard policy (`security::Policy`) keeps this set. `pairing_api::qr_host` and `network_api::urls` take the first IPv4 entry of it.
- `if_addrs` gives the interface name of each address, but the station drops the name.
- A background task reads the interface list every 10 s (ADR-013). The request path does no system call (A4).
- `NetworkSettings` has `x-apply: restart` at struct level. A field can set `x-apply: live` (as `pairing_ttl_s` does).

## Goals / Non-Goals

**Goals:**
- A good default without user action on a typical laptop with Docker or a VM bridge.
- One rule for both QR codes.
- A choice that persists and that applies without a restart.

**Non-Goals:**
- Reachability probes. The station does not test whether a remote device can reach an address.
- Changes to the `Host` and `Origin` allow-list. Each LAN address stays allowed.

## Decisions

### D1. Rank order of the LAN addresses

The refresh task builds an ordered list of `LanAddress { host, interface, kind }`. The sort key is `(rank, route metric, interface name, address)`.

| Rank | Kind | Rule |
|---|---|---|
| 0 | `default_route` | The interface has an IPv4 default route in `/proc/net/route` (destination `00000000`, flag `RTF_UP`). A lower metric comes first. |
| 1 | `lan` | Other IPv4 addresses that are not loopback. |
| 2 | `virtual` | Name prefix `docker`, `br-`, `veth`, `virbr`, `vmnet`, `vboxnet`, `lxcbr`, `lxdbr`, `podman`, `cni`, `flannel` or `cali`, or a link-local address (`169.254.0.0/16`). |
| 3 | `mdns` | `<host name>.local`, only while the station advertises it. |

- The route rule comes first, because it is correct also for a name that the prefix list does not know.
- When `/proc/net/route` cannot be read, no address gets rank 0, and the station logs one warning. The prefix rule still moves `docker0` to the end.
- A pure function takes the interface list and the route table text. Unit tests use fake input.
- Alternative: probe each address from outside. Rejected: the station has no remote peer to probe with, and A14 forbids outbound connections.
- Alternative: prefix list only. Rejected: unknown virtual names would still sort as text.

### D2. Where the ordered list lives

`Policy::with_lan_hosts` takes the ordered list. It keeps the set for the guard and the ordered list for the QR rule. The refresh task already replaces the policy atomically, so the request path only loads it. The equality check of `LanHosts::update` compares the ordered list, so a rank change also publishes a new policy.

### D3. Setting `network.qr_host`

- Type `Option<String>`, default `null`, `x-apply: live`, scope App.
- Value: an IPv4 address in dotted form, or a host name that passes `network::valid_host_name`. A value with `:` or `/` is refused.
- The core settings validator checks the value. The station does not require that the host exists now, because DHCP can change the addresses.
- Alternative: a per-request `host` field on `pairing/start`. Rejected: the URL QR code also needs it, and the owner would select it again after each reload.
- Alternative: store the interface name. Rejected: the owner sees URLs, and a host name such as `range-pc.local` has no interface.

### D4. QR host rule

`qr_host(policy, settings, request Host)`:
1. `network.qr_host` with the bound port, when it is in the current ordered list.
2. Else the first entry of the ordered list.
3. Else the `Host` of the request (pairing only, as now).

`GET /api/v1/network` returns `qr_url` (the URL of the QR code), `qr_host` (the stored value) and `qr_host_available`. `qr_svg` is the QR code of `qr_url`.

### D5. UI

Settings → Network shows a `<select data-setting-key="network.qr_host">` under the URL list. The first option is "Automatic (<first URL>)". Each other option is a URL of `addresses`, with the interface name in brackets. A change sends the settings patch, then reloads `GET /api/v1/network`. When `qr_host_available` is false, the page shows a note with the stored host. The settings coverage test (FR-SET-001) then finds the key.

### D6. ADR

ADR-016 in `oosst-spec/docs/15-technology-decisions.md` records D1 and D3.

## Risks / Trade-offs

- [The route table format differs on other platforms] → The parser is Linux only (Q-PLAT-2). Other platforms get no rank 0 and use the prefix rule.
- [A VPN interface such as `wg0` or `tailscale0` gets rank 1] → This is correct for a remote coach on the VPN. The owner can select another address.
- [The `urls` order changes] → Clients must not depend on the order (docs/17 §5). The web UI reads `qr_url`.

## Migration Plan

- The new key has a default, so the stored settings files stay valid.
- Rollback: `NetworkSettings` has `deny_unknown_fields`, so an older station can refuse the stored key `network.qr_host`. Task 1.2 checks the behaviour of the station for an unknown stored key. If the station refuses it, appendix A tells the owner to remove the key before a downgrade.
