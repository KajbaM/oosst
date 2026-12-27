import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import NetworkSettings from './NetworkSettings';
import { announcePairingEvent } from './pairing';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const WIFI = 'http://192.168.100.9:8080/';
const DOCKER = 'http://172.17.0.1:8080/';
const MDNS = 'http://range-pc.local:8080/';

/** `GET /api/v1/network` with the QR code values of `qr`. */
function network(qr: { qr_url: string; qr_host: string | null; qr_host_available: boolean }) {
  return {
    lan_enabled: true,
    mdns: true,
    mdns_state: { state: 'advertising' },
    port: 8080,
    urls: [WIFI, DOCKER, MDNS],
    addresses: [
      { url: WIFI, host: '192.168.100.9', interface: 'wlp0s20f3', kind: 'default_route' },
      { url: DOCKER, host: '172.17.0.1', interface: 'docker0', kind: 'virtual' },
      { url: MDNS, host: 'range-pc.local', interface: null, kind: 'mdns' },
    ],
    qr_svg: '<svg xmlns="http://www.w3.org/2000/svg"></svg>',
    restart_required: false,
    ...qr,
  };
}

describe('FR-SET-008 QR code address', () => {
  let container: HTMLDivElement;
  let root: Root;
  let info = network({ qr_url: WIFI, qr_host: null, qr_host_available: true });
  const patches: unknown[] = [];

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    patches.length = 0;
    info = network({ qr_url: WIFI, qr_host: null, qr_host_available: true });
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        const reply = (body: unknown) => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (path === '/api/v1/network') return reply(info);
        if (path === '/api/v1/settings/app' && init?.method === 'PATCH') {
          patches.push(JSON.parse(String(init.body)));
          return reply({});
        }
        if (path === '/api/v1/settings/app') {
          return reply({ settings: { network: { lan_enabled: true, mdns: true, qr_host: info.qr_host } } });
        }
        if (path === '/api/v1/pairing/clients') return reply({ clients: [] });
        return reply(null);
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  async function render() {
    await act(async () => {
      root.render(createElement(NetworkSettings));
    });
  }

  const select = () => container.querySelector<HTMLSelectElement>('select[aria-label="QR code address"]');

  async function choose(value: string) {
    await act(async () => {
      const element = select();
      if (!element) throw new Error('no QR code address selection');
      element.value = value;
      element.dispatchEvent(new Event('change', { bubbles: true }));
    });
  }

  it('fr_set_008_lists_automatic_and_each_address_with_its_interface', async () => {
    await render();
    const element = select();
    expect(element?.dataset.settingKey).toBe('network.qr_host');
    expect([...(element?.options ?? [])].map((option) => [option.value, option.textContent])).toEqual([
      ['', `Automatic (${WIFI})`],
      ['192.168.100.9', `${WIFI} (wlp0s20f3)`],
      ['172.17.0.1', `${DOCKER} (docker0)`],
      ['range-pc.local', MDNS],
    ]);
    expect(element?.value).toBe('');
    expect(container.querySelector('img.network-qr')?.getAttribute('alt')).toBe(`QR code of ${WIFI}`);
    expect(container.querySelector('[aria-label="QR code address not available"]')).toBeNull();
  });

  it('fr_set_008_a_change_sends_the_network_qr_host_patch', async () => {
    await render();
    info = network({ qr_url: DOCKER, qr_host: '172.17.0.1', qr_host_available: true });
    await choose('172.17.0.1');
    expect(patches).toEqual([{ network: { qr_host: '172.17.0.1' } }]);
    expect(select()?.value).toBe('172.17.0.1');
    expect(container.querySelector('img.network-qr')?.getAttribute('alt')).toBe(`QR code of ${DOCKER}`);
    info = network({ qr_url: WIFI, qr_host: null, qr_host_available: true });
    await choose('');
    expect(patches).toEqual([{ network: { qr_host: '172.17.0.1' } }, { network: { qr_host: null } }]);
    expect(select()?.value).toBe('');
  });

  it('fr_set_008_shows_a_note_when_the_selected_host_is_not_available', async () => {
    info = network({ qr_url: WIFI, qr_host: '10.0.0.5', qr_host_available: false });
    await render();
    const note = container.querySelector('[aria-label="QR code address not available"]');
    expect(note?.textContent).toBe(
      `The selected address 10.0.0.5 is not available now. The QR code uses ${WIFI}.`,
    );
    // The stored value stays visible, so the owner can see and change it.
    expect(select()?.value).toBe('10.0.0.5');
    expect(select()?.selectedOptions[0]?.textContent).toBe('10.0.0.5 (not available)');
  });
});

describe('FR-NET-014 the end of an open pairing', () => {
  let container: HTMLDivElement;
  let root: Root;
  let sent: string[];
  let refuse = false;

  beforeEach(async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    sent = [];
    refuse = false;
    const started = {
      role: 'viewer',
      pin: '123456',
      qr_payload: `${WIFI}pair#t=x`,
      qr_svg: '<svg/>',
      ttl_s: 300,
    };
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        if (init?.method) sent.push(`${init.method} ${path}`);
        if (path === '/api/v1/network')
          return Promise.resolve(
            Response.json(network({ qr_url: WIFI, qr_host: null, qr_host_available: true })),
          );
        if (path === '/api/v1/settings/app')
          return Promise.resolve(Response.json({ settings: { network: { lan_enabled: true, mdns: true } } }));
        if (path === '/api/v1/pairing/start') return Promise.resolve(Response.json(started));
        if (path === '/api/v1/pairing')
          return Promise.resolve(
            refuse
              ? Response.json({ error: { message: 'no answer' } }, { status: 500 })
              : Response.json({ ended: true }),
          );
        return Promise.resolve(Response.json({ clients: [] }));
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    await act(async () => root.render(createElement(NetworkSettings)));
    await press('Add device');
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  const press = (name: string) =>
    act(async () => {
      [...container.querySelectorAll('button')].find((item) => item.textContent?.trim() === name)?.click();
    });
  const pin = () => container.querySelector('.network-pin')?.textContent ?? null;

  it('fr_net_014_cancel_ends_the_pairing_at_the_station', async () => {
    expect(pin()).toBe('123456');
    // The PIN still works at the station: the panel stays.
    refuse = true;
    await press('Cancel pairing');
    expect(pin()).toBe('123456');
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('no answer');
    refuse = false;
    await press('Cancel pairing');
    expect(pin()).toBeNull();
    expect(sent.at(-1)).toBe('DELETE /api/v1/pairing');
    expect(container.textContent).toContain('The pairing is cancelled.');
  });

  it('fr_net_014_too_many_wrong_pins_close_the_panel', async () => {
    act(() => announcePairingEvent({ type: 'pairing.ended', data: { failures: 5 } }));
    expect(pin()).toBeNull();
    expect(container.textContent).toContain('The pairing ended after too many wrong PINs.');
  });
});

describe('FR-NET-001 Windows firewall note', () => {
  let container: HTMLDivElement;
  let root: Root;
  const program = 'C:\\Users\\Ana\\AppData\\Local\\Programs\\OOSST\\oosst-station.exe';
  const commands = [
    `netsh advfirewall firewall delete rule name=all program="${program}"`,
    `netsh advfirewall firewall add rule name="OOSST station" dir=in action=allow program="${program}" profile=private enable=yes`,
  ];
  let firewall: unknown = null;
  let lanEnabled = true;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    firewall = null;
    lanEnabled = true;
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string) => {
        const reply = (body: unknown) => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
        if (path === '/api/v1/network') {
          return reply({
            ...network({ qr_url: WIFI, qr_host: null, qr_host_available: true }),
            lan_enabled: lanEnabled,
            firewall,
          });
        }
        if (path === '/api/v1/settings/app') {
          return reply({ settings: { network: { lan_enabled: lanEnabled, mdns: true, qr_host: null } } });
        }
        if (path === '/api/v1/pairing/clients') return reply({ clients: [] });
        return reply(null);
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  async function render() {
    await act(async () => {
      root.render(createElement(NetworkSettings));
    });
  }

  const note = () => container.querySelector('[aria-label="Windows Defender Firewall"]');

  it('fr_net_001_windows_shows_the_program_and_the_administrator_commands', async () => {
    firewall = { system: 'windows', program, profile: 'private', commands };
    await render();
    const element = note();
    expect(element?.textContent).toContain(
      'Windows Defender Firewall must allow oosst-station.exe on private networks.',
    );
    expect(element?.textContent).toContain(program);
    expect(element?.querySelector('code')?.textContent).toBe(commands.join('\n'));
    expect(element?.querySelector('a.help-link')?.getAttribute('href')).toBe('/help/install/windows.html');
  });

  it('fr_net_001_no_firewall_note_on_other_systems_or_with_lan_access_off', async () => {
    await render();
    expect(note()).toBeNull();
    act(() => root.unmount());
    root = createRoot(container);
    firewall = { system: 'windows', program, profile: 'private', commands };
    lanEnabled = false;
    await render();
    expect(note()).toBeNull();
  });
});
